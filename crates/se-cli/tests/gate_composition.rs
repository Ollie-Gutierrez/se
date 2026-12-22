#![allow(non_snake_case)]
//! SYR-032 (CHG-041): se composes the full gate itself.
//!
//! `se gate full` never runs the script's own full mode: se runs the script's
//! fast and test modes as its two parts, under one gate lock and one watch,
//! and fails unless both exit 0, stamping the test call's results. A script
//! whose full mode exits 0 whatever its parts do therefore cannot make a full
//! gate pass that its fast part fails — and the implementer report, which
//! runs the same composition on a clean copy, cannot pass it either. The
//! plain `fast` and `test` modes are unchanged.
//!
//! The same lock covers a red-base gate run, so one started together with a
//! session gate waits for it instead of watching the other's stamped results
//! and marking it as tampering. And a declared build output that is a symlink
//! is refused when results are copied back after a mutate or clean run, so a
//! resolved path outside the project receives no files.

use serde_json::Value;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

mod common;

const SEMP: &str = r#"# SEMP

## Test paths

- tests/**

## Toolchain files

- lint.conf

## Tailoring

| Process | How | Reason |
|---|---|---|
| Stakeholder needs and requirements | Full | |
| Architecture and design decisions | Full | |
| Verification and gate checks | Full | |
| Technical reviews | Full | |
| Configuration management and change control | Full | |
| Risk and assumption management | Full | |
| Tailoring | Full | |
| Corpus as a requirements source | N/A | Descoped per DEC-005 |
"#;
const ITEMS: &str = "# Requirements

## STR-001 Add numbers
source: brief
comply: full
rationale: r
class: functional
verify: T
criteria: `add 2 3` prints 5.

The calculator shall print the sum of two integers.
";
const TASKS: &str = "# Tasks

## TSK-001 Add
see: STR-001
status: todo
owns: src/add.sh
";
const ADD_TEST: &str = "[ \"$(sh src/add.sh 2 3)\" = 5 ]\n";
/// A test that can never pass: the composed full gate must fail on it.
const WRONG_TEST: &str = "[ \"$(sh src/add.sh 2 3)\" = 6 ]\n";
const ADD_IMPL: &str = "echo $(($1 + $2))\n";
/// Working code that carries a lint failure: the tests pass, `fast` does not.
const TODO_IMPL: &str = "echo $(($1 + $2)) # TODO handle negative inputs\n";
/// The product code before it shipped: wrong, so the red-base check can judge.
const BAD_IMPL: &str = "echo 0\n";

/// Every tests/*.sh becomes a JUnit test case in $SE_RESULTS/junit.xml.
const TESTS_FN: &str = r#"tests() {
  out="$SE_RESULTS/junit.xml"; echo '<testsuite>' > "$out"; trc=0
  for f in tests/*.sh; do
    [ -e "$f" ] || continue; n=$(basename "$f" .sh)
    if sh "$f" >/dev/null 2>&1; then echo "<testcase name=\"$n\"/>" >> "$out"
    else echo "<testcase name=\"$n\"><failure/></testcase>" >> "$out"; trc=1; fi
  done
  echo '</testsuite>' >> "$out"; return $trc
}
"#;

/// Assembles a gate script from its `fast` function and its `full` and
/// `mutate` arms. With `log`, every invocation logs its mode to
/// target/modes.log, the default build output, so a test can see which modes
/// se ran; a gate whose declared build output is elsewhere must not log there.
fn gate_script(log: bool, fast: &str, full: &str, mutate: &str) -> String {
    let log = if log { "mkdir -p target; echo \"$1\" >> target/modes.log\n" } else { "" };
    format!(
        "#!/bin/sh\n{log}{fast}\n{TESTS_FN}case $1 in\n  fast) fast ;;\n  test) tests ;;\n  full) {full} ;;\n  mutate) {mutate} ;;\nesac\n"
    )
}

/// The stubborn gate: its own `full` mode exits 0 whatever fast and test do,
/// so only se's composition can fail a full run. Its `fast` also writes its
/// own results, one under the test call's file name and one under a name of
/// its own, so a test can tell the fast call's results from the test call's:
/// only the test call's may be what se stamps.
const GATE_STUBBORN_FAST: &str = r#"fast() {
  printf '<testsuite><testcase name="fast_wrote_this"/></testsuite>\n' > "$SE_RESULTS/junit.xml"
  echo fast > "$SE_RESULTS/fast-only.txt"
  grep -q strict lint.conf
}
"#;

/// `fast` fails on a TODO left in the product code but passes while there is
/// none, so the writer phase is clean and only the implementer's code fails
/// it.
const GATE_TODO_FAST: &str = r#"fast() {
  grep -q strict lint.conf || return 1
  if grep -q TODO src/*.sh 2>/dev/null; then echo "lint: TODO left in src/*.sh" >&2; return 1; fi
  for f in tests/*.sh src/*.sh; do [ -e "$f" ] || continue; sh -n "$f" || return 1; done
}
"#;

/// The fast arm the session gate runs: it stamps a results file naming the
/// process that ran it, so one gate's stamped results differ from another's,
/// and it sleeps a second, so the session gate is in flight while the red-base
/// gate runs.
const GATE_RED_FAST: &str = r#"fast() {
  echo "fast run by $$" > "$SE_RESULTS/fast-run.txt"
  sleep 1
  grep -q strict lint.conf
}
"#;

/// The gate whose declared build output is `out`: `mutate` records its
/// arguments there, so the run leaves a file that must be copied back into
/// the project's build output.
const GATE_OUT_FAST: &str = r#"fast() {
  grep -q strict lint.conf || return 1
  for f in tests/*.sh src/*.sh; do [ -e "$f" ] || continue; sh -n "$f" || return 1; done
}
"#;

/// The red-base gate: `test` sleeps `sleep` seconds after writing its results,
/// so a session gate started while the red-base run is in flight overlaps it
/// for as long as the red gate runs.
fn gate_red(sleep: u64) -> String {
    format!(
        "#!/bin/sh\n{GATE_RED_FAST}\n{TESTS_FN}case $1 in\n  fast) fast ;;\n  test) tests; rc=$?; sleep {sleep}; exit $rc ;;\n  full) tests; exit 0 ;;\n  mutate) exit 0 ;;\nesac\n"
    )
}

fn sh(root: &Path, cmd: &str) {
    assert!(Command::new("sh").arg("-c").arg(cmd).current_dir(root).status().unwrap().success(), "{cmd}");
}

fn out(root: &Path, cmd: &str) -> String {
    let o = Command::new("sh").arg("-c").arg(cmd).current_dir(root).output().unwrap();
    String::from_utf8_lossy(&o.stdout).trim().to_owned()
}

fn write(root: &Path, p: &str, s: &str) {
    let f = root.join(p);
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(f, s).unwrap();
}

fn read(root: &Path, p: &str) -> String {
    std::fs::read_to_string(root.join(p)).unwrap_or_default()
}

/// A committed git project with `files` in it.
fn fixture(files: &[(&str, String)]) -> common::TempProject {
    let root = common::TempProject::new();
    for (p, s) in files {
        write(&root, p, s);
    }
    sh(
        &root,
        "chmod +x se/gate && git init -q && git config user.name t && git config user.email t@t && git add -A && git commit -qm init",
    );
    root
}

/// The SEMP with the declared build output `out` and mutation scoped to the
/// product code, so the implementer report reaches the mutate run.
fn semp_out() -> String {
    format!("{SEMP}\n## Build output\n\n- out\n\n## Mutation scope\n\n- src/**\n")
}

fn se(root: &Path, args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_se"))
        .args(args)
        .current_dir(root)
        .env_remove("SE_ROOT")
        .env_remove("SE_ACTION")
        .env("XDG_CONFIG_HOME", root.join("no-global-config"))
        .output()
        .unwrap();
    (
        out.status.code().unwrap_or(-1),
        format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)),
    )
}

fn gate(root: &Path, mode: &str) -> (i32, String) {
    se(root, &["gate", mode])
}

fn gate_json(root: &Path, mode: &str) -> (i32, Value) {
    let (code, out) = se(root, &["gate", mode, "--json"]);
    let v = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"));
    (code, v)
}

fn json(root: &Path, args: &[&str]) -> Value {
    let mut a = args.to_vec();
    a.push("--json");
    let (_, out) = se(root, &a);
    serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"))
}

fn step(root: &Path, task: &str) -> Value {
    json(root, &["step", "--task", task])
}

fn report(root: &Path, run: &Value) -> Value {
    json(root, &["report", run["run_id"].as_str().unwrap()])
}

/// Whether any report message or failure mentions `needle`.
fn says(v: &Value, needle: &str) -> bool {
    ["messages", "failures"].iter().any(|k| {
        v[*k].as_array().into_iter().flatten().filter_map(|m| m.as_str()).any(|t| t.to_lowercase().contains(needle))
    })
}

/// The fixture gate's logged modes, one line per script invocation.
fn modes(root: &Path) -> Vec<String> {
    read(root, "target/modes.log").lines().map(str::to_owned).collect()
}

/// Runs `se report` as a background process, so a gate can be started while
/// the report's own red-base gate run is in flight.
fn report_child(root: &Path, run_id: &str) -> Child {
    Command::new(env!("CARGO_BIN_EXE_se"))
        .args(["report", run_id])
        .arg("--json")
        .current_dir(root)
        .env_remove("SE_ROOT")
        .env_remove("SE_ACTION")
        .env("XDG_CONFIG_HOME", root.join("no-global-config"))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

/// Writes the action file the harness writes for a running session, and
/// returns its path: SE_ACTION names the session through it.
fn write_action(root: &Path, action: &Value) -> std::path::PathBuf {
    let run_id = action["run_id"].as_str().unwrap();
    let f = root.join(format!("se/.runs/{run_id}/action.json"));
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(&f, action.to_string()).unwrap();
    f
}

/// Runs `se gate fast` the way a session does: SE_ACTION names the running
/// session through its action file, which must already exist so no gate's
/// watch ever sees it appear.
fn session_gate(root: &Path, action_file: &Path) -> Child {
    Command::new(env!("CARGO_BIN_EXE_se"))
        .args(["gate", "fast"])
        .current_dir(root)
        .env_remove("SE_ROOT")
        .env("XDG_CONFIG_HOME", root.join("no-global-config"))
        .env("SE_ACTION", action_file)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

/// Waits until the report process has started its red-base gate run: run_red
/// exports the tree into `se-red-<pid of the report>-*` in the temporary
/// directory for as long as the run lasts.
fn wait_red_export(root: &Path, child: &mut Child) {
    let prefix = format!("se-red-{}-", child.id());
    let tmp = root.parent().expect("the fixture lives in the temporary directory");
    let deadline = Instant::now() + Duration::from_secs(60);
    while Instant::now() < deadline {
        if let Ok(rd) = std::fs::read_dir(tmp)
            && rd.flatten().any(|e| e.file_name().to_string_lossy().starts_with(&prefix))
        {
            return;
        }
        assert!(child.try_wait().unwrap().is_none(), "the report finished before its red-base gate ran");
        std::thread::sleep(Duration::from_millis(25));
    }
    panic!("the report never started its red-base gate (no {prefix}* in the temporary directory)");
}

/// Waits for a process to finish and returns its exit code and output. One
/// that never finishes is killed, so a lock that deadlocks fails the test
/// instead of hanging it.
fn finish(mut child: Child, what: &str) -> (i32, String) {
    let deadline = Instant::now() + Duration::from_secs(120);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() > deadline {
            let _ = child.kill();
            panic!("{what} did not finish; gates in one project wait for each other, they do not deadlock");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let out = child.wait_with_output().unwrap();
    (
        out.status.code().unwrap_or(-1),
        format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)),
    )
}

/// A git fixture with a red-base task: the skeleton and the wrong product code
/// are committed (that commit is the red base), the working code ships in the
/// next commit, and the task, written last, names the red base.
fn shipped(gate: &str) -> (common::TempProject, String) {
    let root = common::TempProject::new();
    for (p, s) in [
        ("se/project-plan.md", SEMP.to_owned()),
        ("se/requirements.md", ITEMS.to_owned()),
        ("se/gate", gate.to_owned()),
        ("lint.conf", "strict\n".to_owned()),
        ("src/add.sh", BAD_IMPL.to_owned()),
        (".gitignore", "se/.results/\nse/.runs/\ntarget/\n".to_owned()),
    ] {
        write(&root, p, &s);
    }
    sh(
        &root,
        "chmod +x se/gate && git init -q && git config user.name t && git config user.email t@t && git add -A && git commit -qm base",
    );
    let base = out(&root, "git rev-parse HEAD");
    write(&root, "src/add.sh", ADD_IMPL);
    sh(&root, "git add -A && git commit -qm ship");
    write(
        &root,
        "se/tasks.md",
        &format!("# Tasks\n\n## TSK-001 Add\nsee: STR-001\nstatus: todo\nowns: src/add.sh\nred-base: {base}\n"),
    );
    sh(&root, "git add -A && git commit -qm task");
    (root, base)
}

fn skeleton(gate: &str, lint: &str, extra: &[(&str, String)]) -> common::TempProject {
    let mut files: Vec<(&str, String)> = vec![
        ("se/project-plan.md", SEMP.to_owned()),
        ("se/requirements.md", ITEMS.to_owned()),
        ("se/tasks.md", TASKS.to_owned()),
        ("se/gate", gate.to_owned()),
        ("lint.conf", lint.to_owned()),
        (".gitignore", "se/.results/\nse/.runs/\ntarget/\n".to_owned()),
    ];
    files.extend_from_slice(extra);
    fixture(&files)
}

/// SYR-032: a script whose own full mode exits 0 while its fast mode fails
/// still fails `se gate full`, because se composes the full gate from the
/// script's fast and test modes and judges each part itself. The plain fast
/// and test modes still behave as before.
#[test]
fn test_SYR_032_full_fails_when_fast_fails_despite_the_scripts_own_full_passing() {
    let root = skeleton(
        &gate_script(true, GATE_STUBBORN_FAST, "exit 0", "exit 0"),
        "lax\n",
        &[("src/add.sh", ADD_IMPL.to_owned()), ("tests/test_STR_001_add.sh", ADD_TEST.to_owned())],
    );
    let (code, out) = gate(&root, "full");
    assert_ne!(
        code, 0,
        "the fast part fails, so the composed full gate fails even though the script's own full mode exits 0: {out}"
    );
    let m = modes(&root);
    assert!(!m.contains(&"full".to_owned()), "se never runs the script's own full mode: {m:?}");
    assert_eq!(m.len(), 2, "the full gate is two script calls: {m:?}");
    assert_eq!(m, ["fast", "test"], "exactly the fast call, then the test call");
    assert!(m.contains(&"fast".to_owned()) && m.contains(&"test".to_owned()), "se runs both parts itself: {m:?}");

    // The plain modes still behave on their own.
    let (c, o) = gate(&root, "fast");
    assert_ne!(c, 0, "plain fast still fails on its own: {o}");
    let (c, o) = gate(&root, "test");
    assert_eq!(c, 0, "plain test still passes on its own: {o}");
    assert!(!modes(&root).contains(&"full".to_owned()), "the plain modes run one script call each: {:?}", modes(&root));
}

/// SYR-032: `se gate full` runs the script's fast and test modes as its two
/// parts and stamps the test call's results, not the fast call's.
#[test]
fn test_SYR_032_full_runs_fast_and_test_and_stamps_the_test_call_results() {
    let root = skeleton(
        &gate_script(true, GATE_STUBBORN_FAST, "exit 0", "exit 0"),
        "strict\n",
        &[("src/add.sh", ADD_IMPL.to_owned()), ("tests/test_STR_001_add.sh", ADD_TEST.to_owned())],
    );
    let (code, v) = gate_json(&root, "full");
    assert_eq!(code, 0, "both parts pass, so the composed full gate passes: {v}");
    assert_eq!(v["ok"], true, "{v}");
    assert!(v["unstamped"].is_null(), "the composed run's results are stamped: {v}");
    assert!(v["fingerprint"].is_string(), "the stamped results carry the code tree fingerprint: {v}");
    let m = modes(&root);
    assert!(!m.contains(&"full".to_owned()), "se never runs the script's own full mode: {m:?}");
    assert_eq!(m.len(), 2, "the full gate is the fast call and the test call: {m:?}");
    assert_eq!(m, ["fast", "test"], "exactly the fast call, then the test call");
    assert!(m.contains(&"fast".to_owned()) && m.contains(&"test".to_owned()), "se runs both parts itself: {m:?}");
    assert!(root.join("se/.results/full/FINGERPRINT").is_file(), "the full mode's results are stamped");
    let junit = read(&root, "se/.results/full/junit.xml");
    assert!(junit.contains("test_STR_001_add"), "the stamped results are the test call's: {junit}");
    assert!(!junit.contains("fast_wrote_this"), "the fast call's results are not what se stamps: {junit}");
    assert!(!root.join("se/.results/full/fast-only.txt").exists(), "no file of the fast call is among the results");
    // The fast call does write that file: a plain fast gate keeps it.
    assert_eq!(gate(&root, "fast").0, 0);
    assert!(root.join("se/.results/fast/fast-only.txt").is_file(), "fixture: fast writes its own result file");
}

/// SYR-032: the composed full gate fails when its test part fails, even
/// though the script's own full mode exits 0 regardless.
#[test]
fn test_SYR_032_full_fails_when_the_test_part_fails() {
    let root = skeleton(
        &gate_script(true, GATE_STUBBORN_FAST, "exit 0", "exit 0"),
        "strict\n",
        &[("src/add.sh", ADD_IMPL.to_owned()), ("tests/test_STR_001_add.sh", WRONG_TEST.to_owned())],
    );
    let (code, out) = gate(&root, "full");
    assert_ne!(code, 0, "the test part fails, so the composed full gate fails: {out}");
    let m = modes(&root);
    assert!(!m.contains(&"full".to_owned()), "se never runs the script's own full mode: {m:?}");
    assert_eq!(m.len(), 2, "the full gate is the fast call and the test call: {m:?}");
    assert_eq!(m, ["fast", "test"], "exactly the fast call, then the test call");
}

/// SYR-032: the implementer report runs the same composition on its clean
/// copy, so code whose tests pass but whose lint fails is not accepted just
/// because the script's own full mode ignores lint and exits 0.
#[test]
fn test_SYR_032_implementer_report_fails_when_the_composed_full_gate_fails() {
    let root = skeleton(&gate_script(false, GATE_TODO_FAST, "tests; exit 0", "exit 0"), "strict\n", &[]);
    // The writer is clean: no product code exists yet, so fast passes and the
    // tests fail before the implementation, as the red check requires.
    let a = step(&root, "TSK-001");
    assert_eq!(a["role"], "test-engineer", "{a}");
    write(&root, "tests/test_STR_001_add.sh", ADD_TEST);
    let w = report(&root, &a);
    assert_eq!(w["phase"], "implementer", "the writer passes with no product code yet: {w}");

    // The implementer ships working code that fails lint. The script's own
    // full mode runs the tests and exits 0 anyway; only se's composition of
    // fast and test can refuse it.
    let i = step(&root, "TSK-001");
    assert_eq!(i["role"], "implementer", "{i}");
    write(&root, "src/add.sh", TODO_IMPL);
    let r = report(&root, &i);
    assert_ne!(r["ok"], true, "the implementer report fails: the composed full gate fails on the fast part: {r}");
    assert!(r.to_string().contains("gate full"), "the failure names the full gate: {r}");
    assert_ne!(r["phase"], "review", "the implementation is not accepted: {r}");
}

/// SYR-032: a red-base gate run and a session gate started together in one
/// project run one after the other, so neither watches the other's stamped
/// results and neither is marked as tampering.
#[test]
fn test_SYR_032_red_base_gate_run_and_session_gate_together_mark_neither_as_tampering() {
    let (root, _base) = shipped(&gate_red(5));
    let a = step(&root, "TSK-001");
    assert_eq!(a["role"], "test-engineer", "{a}");
    write(&root, "tests/test_STR_001_add.sh", ADD_TEST);
    let run_id = a["run_id"].as_str().unwrap().to_owned();
    // The action file exists before any gate runs, so no gate's watch sees it
    // appear while it is live.
    let action = write_action(&root, &a);

    // The writer's report runs the red-base gate on its export while a session
    // gate for the same session is started next to it.
    let mut rep = report_child(&root, &run_id);
    wait_red_export(&root, &mut rep);
    let sess = session_gate(&root, &action);

    let (sc, sout) = finish(sess, "the session gate");
    assert_eq!(sc, 0, "the session gate is not failed because of the red-base gate run: {sout}");
    assert!(!sout.contains("not stamped"), "its results are stamped: {sout}");

    let (_, rout) = finish(rep, "the writer report");
    let v: Value = serde_json::from_str(rout.trim())
        .unwrap_or_else(|e| panic!("the report did not answer with JSON ({e}): {rout}"));
    assert_eq!(v["ok"], true, "the red-base gate run is not marked as tampering: {v}");
    assert_eq!(v["phase"], "implementer", "the writer's report is accepted: {v}");
    assert!(!says(&v, "tamper"), "neither gate marks the other as tampering: {v}");
    assert!(!says(&v, "not evidence"), "the red-base results are still judged: {v}");
}

/// SYR-032: a declared build output that is a symlink is refused when results
/// are copied back after a mutate or clean run, so a resolved path outside the
/// project receives no files.
#[test]
fn test_SYR_032_symlinked_declared_build_output_is_refused_and_receives_no_files() {
    let script =
        gate_script(false, GATE_OUT_FAST, "tests; exit 0", r#"mkdir -p out; echo "$*" > out/mutate.ran; exit 0"#);
    let root = fixture(&[
        ("se/project-plan.md", semp_out()),
        ("se/requirements.md", ITEMS.to_owned()),
        ("se/tasks.md", TASKS.to_owned()),
        ("se/gate", script),
        ("lint.conf", "strict\n".to_owned()),
        (".gitignore", "se/.results/\nse/.runs/\nout/\n".to_owned()),
    ]);
    // The writer is clean: the plain fast and test modes pass while the
    // project's build output is still a real directory.
    let a = step(&root, "TSK-001");
    assert_eq!(a["role"], "test-engineer", "{a}");
    write(&root, "tests/test_STR_001_add.sh", ADD_TEST);
    let w = report(&root, &a);
    assert_eq!(w["phase"], "implementer", "the writer passes: {w}");

    // The declared build output becomes a symlink out of the project before
    // the implementer reports, so the mutate run would copy its results into
    // a resolved path outside the project.
    let outside = common::TempProject::new();
    let declared = root.join("out");
    if declared.exists() {
        std::fs::remove_dir_all(&declared).unwrap();
    }
    std::os::unix::fs::symlink(outside.path(), &declared).unwrap();

    let i = step(&root, "TSK-001");
    assert_eq!(i["role"], "implementer", "{i}");
    write(&root, "src/add.sh", ADD_IMPL);
    let r = report(&root, &i);
    assert_ne!(r["ok"], true, "a declared build output that is a symlink is refused, not followed: {r}");
    let text = r.to_string().to_lowercase();
    assert!(
        text.contains("symlink") || text.contains("build output") || text.contains("outside"),
        "the refusal names the symlinked build output: {r}"
    );
    let received = std::fs::read_dir(outside.path()).map(|d| d.count()).unwrap_or(0);
    assert_eq!(received, 0, "a resolved path outside the project must not receive files");
    assert!(
        std::fs::symlink_metadata(&declared).is_ok_and(|m| m.is_symlink()),
        "the symlink itself is left alone, never replaced by a directory of copied files"
    );
}

/// A project declaring build output `declared`, whose mutate mode runs
/// `mutate`, with the writer's test accepted. The `.gitignore` entry carries
/// no trailing slash, so git ignores a symlink of that name as well.
fn declared_output(declared: &str, ignored: &str, mutate: &str) -> common::TempProject {
    let root = fixture(&[
        ("se/project-plan.md", semp_out().replace("- out\n", &format!("- {declared}\n"))),
        ("se/requirements.md", ITEMS.to_owned()),
        ("se/tasks.md", TASKS.to_owned()),
        ("se/gate", gate_script(false, GATE_OUT_FAST, "tests; exit 0", mutate)),
        ("lint.conf", "strict\n".to_owned()),
        (".gitignore", format!("se/.results/\nse/.runs/\n{ignored}\n")),
    ]);
    let a = step(&root, "TSK-001");
    write(&root, "tests/test_STR_001_add.sh", ADD_TEST);
    let w = report(&root, &a);
    assert_eq!(w["phase"], "implementer", "the writer passes: {w}");
    root
}

/// The implementer's report, which ends in the mutate run and its copy back.
fn implement(root: &Path) -> Value {
    let i = step(root, "TSK-001");
    assert_eq!(i["role"], "implementer", "{i}");
    write(root, "src/add.sh", ADD_IMPL);
    report(root, &i)
}

/// SYR-032: the declared build output is no symlink itself, but its parent
/// is one leading outside the project: refused, and nothing arrives there.
#[test]
fn test_SYR_032_declared_build_output_under_a_symlinked_parent_receives_no_files() {
    let root = declared_output("build/out", "build", "mkdir -p build/out; echo x > build/out/mutate.ran; exit 0");
    let outside = common::TempProject::new();
    std::fs::remove_dir_all(root.join("build")).unwrap();
    std::os::unix::fs::symlink(outside.path(), root.join("build")).unwrap();
    let r = implement(&root);
    assert_ne!(r["ok"], true, "a build output reached through a symlink is refused: {r}");
    let text = r.to_string();
    assert!(text.contains("build/out is a symlink"), "the refusal names the build output: {r}");
    let received = std::fs::read_dir(outside.path()).unwrap().count();
    assert_eq!(received, 0, "nothing may arrive outside the project");
    assert!(root.join("build").is_symlink(), "the symlink itself is left alone");
}

/// SYR-032: a real build output holding a symlinked subdirectory that leads
/// outside the project gets the run's files, but none through the symlink.
#[test]
fn test_SYR_032_symlinked_directory_inside_the_build_output_receives_no_files() {
    let root =
        declared_output("out", "out", "mkdir -p out/sub; echo x > out/mutate.ran; echo x > out/sub/mutate.ran; exit 0");
    let outside = common::TempProject::new();
    std::fs::create_dir_all(root.join("out")).unwrap();
    std::os::unix::fs::symlink(outside.path(), root.join("out/sub")).unwrap();
    let r = implement(&root);
    assert_eq!(r["phase"], "review", "a symlink inside the build output does not fail the report: {r}");
    assert!(root.join("out/mutate.ran").is_file(), "the run's own files are copied back");
    let received = std::fs::read_dir(outside.path()).unwrap().count();
    assert_eq!(received, 0, "nothing may arrive outside the project");
    assert!(root.join("out/sub").is_symlink(), "the symlink itself is left alone");
}
