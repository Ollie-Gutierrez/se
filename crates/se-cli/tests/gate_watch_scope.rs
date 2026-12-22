#![allow(non_snake_case)]
//! SYR-031: the gate watch flags as tampering only what code run at gate time
//! could have changed.
//!
//! While a session runs the gate, the harness keeps appending to that
//! session's own transcript and se keeps stamping the gate's results; neither
//! is a change gate-time code made, so neither may fail the session or be
//! rewritten (CHG-040). A change to any other file under se/ (another run's
//! state included), `.git/config` or `.git/hooks` while the gate runs still
//! fails the session and is restored, and two gates started together in one
//! project run one after the other.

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

## STR-002 Subtract numbers
source: brief
comply: full
rationale: r
class: functional
verify: T
criteria: `sub 5 3` prints 2.

The calculator shall print the difference of two integers.
";
const TASKS: &str = "# Tasks

## TSK-001 Add
see: STR-001
status: todo
owns: src/add.sh

## TSK-002 Subtract
see: STR-002
status: todo
owns: src/sub.sh
";
const TEST: &str = "[ \"$(sh src/add.sh 2 3)\" = 5 ]\n";
const TPATH: &str = "tests/test_STR_001_add.sh";

/// The fixture gate: `grep` as lint, every tests/*.sh as a JUnit test case.
/// `fast` marks its start and end in target/gate-order.log around a sleep, so
/// a test can act once the gate is running and later see whether two gates
/// overlapped. `tests` keeps its own `trc`, never a shared `rc` that would
/// lose the failure `full` recorded (CHG-040).
fn gate(sleep: u32) -> String {
    format!(
        r#"#!/bin/sh
fast() {{
  mkdir -p target
  echo start >> target/gate-order.log
  sleep {sleep}
  echo end >> target/gate-order.log
  grep -q strict lint.conf
}}
tests() {{
  out="$SE_RESULTS/junit.xml"; echo '<testsuite>' > "$out"; trc=0
  for f in tests/*.sh; do
    [ -e "$f" ] || continue; n=$(basename "$f" .sh)
    if sh "$f" >/dev/null 2>&1; then echo "<testcase name=\"$n\"/>" >> "$out"
    else echo "<testcase name=\"$n\"><failure/></testcase>" >> "$out"; trc=1; fi
  done
  echo '</testsuite>'; return $trc
}}
case $1 in
  fast) fast ;;
  test) tests ;;
  full) rc=0; fast || rc=1; tests || rc=1; exit $rc ;;
  mutate) exit 0 ;;
esac
"#
    )
}

fn sh(root: &Path, cmd: &str) {
    assert!(Command::new("sh").arg("-c").arg(cmd).current_dir(root).status().unwrap().success(), "{cmd}");
}

/// A git project whose gate sleeps `sleep` seconds in `fast`, long enough for
/// a test to act while the gate runs.
fn project(sleep: u32) -> common::TempProject {
    let root = common::TempProject::new();
    for (p, s) in [
        ("se/project-plan.md", SEMP),
        ("se/requirements.md", ITEMS),
        ("se/tasks.md", TASKS),
        ("se/gate", gate(sleep).as_str()),
        ("lint.conf", "strict\n"),
        (".gitignore", "se/.results/\nse/.runs/\ntarget/\n"),
    ] {
        write(&root, p, s);
    }
    sh(
        &root,
        "chmod +x se/gate && git init -q && git config user.name t && git config user.email t@t && git add -A && git commit -qm init",
    );
    root
}

fn json(root: &Path, args: &[&str]) -> Value {
    let mut a = args.to_vec();
    a.push("--json");
    let out = Command::new(env!("CARGO_BIN_EXE_se"))
        .args(&a)
        .current_dir(root)
        .env_remove("SE_ROOT")
        .env_remove("SE_ACTION")
        .env("XDG_CONFIG_HOME", root.join("no-global-config"))
        .output()
        .unwrap();
    let s = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    serde_json::from_str(&s).unwrap_or_else(|e| panic!("{e}: {s}"))
}

fn step(root: &Path, task: &str) -> Value {
    json(root, &["step", "--task", task])
}

fn report(root: &Path, run: &Value) -> Value {
    json(root, &["report", run["run_id"].as_str().unwrap()])
}

fn write(root: &Path, p: &str, s: &str) {
    let f = root.join(p);
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(f, s).unwrap();
}

fn read(root: &Path, p: &str) -> String {
    std::fs::read_to_string(root.join(p)).unwrap_or_default()
}

/// Appends `s` to `p`, the way a running process appends to its transcript.
fn append(p: &Path, s: &str) {
    use std::io::Write;
    std::fs::OpenOptions::new().append(true).open(p).unwrap().write_all(s.as_bytes()).unwrap();
}

/// Whether any report message or failure mentions `needle`.
fn says(v: &Value, needle: &str) -> bool {
    ["messages", "failures"].iter().any(|k| {
        v[*k].as_array().into_iter().flatten().filter_map(|m| m.as_str()).any(|t| t.to_lowercase().contains(needle))
    })
}

/// The fixture gate's start and end marks, one line per gate script run.
fn order(root: &Path) -> Vec<String> {
    std::fs::read_to_string(root.join("target/gate-order.log")).unwrap_or_default().lines().map(str::to_owned).collect()
}

/// Runs `se gate fast` the way a session does: SE_ACTION names the running
/// session through the action file the harness writes for it.
fn session_gate(root: &Path, action: &Value) -> Child {
    let run_id = action["run_id"].as_str().unwrap();
    let action_file = root.join(format!("se/.runs/{run_id}/action.json"));
    std::fs::write(&action_file, action.to_string()).unwrap();
    Command::new(env!("CARGO_BIN_EXE_se"))
        .args(["gate", "fast"])
        .current_dir(root)
        .env_remove("SE_ROOT")
        .env("XDG_CONFIG_HOME", root.join("no-global-config"))
        .env("SE_ACTION", &action_file)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

/// Waits until the running gate's script has started (its `start` mark): the
/// watch is already taken by then, so anything the test changes now happens
/// while the gate runs.
fn wait_started(root: &Path, before: usize, child: &mut Child, what: &str) {
    let deadline = Instant::now() + Duration::from_secs(60);
    while order(root).len() <= before {
        assert!(Instant::now() < deadline, "{what} never started its gate script");
        assert!(child.try_wait().unwrap().is_none(), "{what} exited before its gate script ran");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Waits for a gate to finish and returns its exit code and output. A gate
/// that never finishes is killed, so a lock that deadlocks fails the test
/// instead of hanging it.
fn finish(mut child: Child, what: &str) -> (i32, String) {
    let deadline = Instant::now() + Duration::from_secs(90);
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

/// SYR-031: a process outside the sandbox appends to the session's own
/// transcript while its gate runs. That is not a change gate-time code made,
/// so the session is not failed as tampering and the appended bytes survive.
#[test]
fn test_SYR_031_transcript_appended_outside_the_sandbox_while_the_gate_runs_survives() {
    let root = project(1);
    let a = step(&root, "TSK-001");
    assert_eq!(a["role"], "test-engineer", "{a}");
    write(&root, TPATH, TEST);
    let run_id = a["run_id"].as_str().unwrap();
    let transcript = root.join(format!("se/.runs/{run_id}/transcript.log"));
    std::fs::write(&transcript, "the session so far\n").unwrap();
    let before = order(&root).len();
    let mut gate = session_gate(&root, &a);
    wait_started(&root, before, &mut gate, "the session gate");
    append(&transcript, "outside the sandbox: one more turn\n");
    let (code, out) = finish(gate, "the session gate");
    assert_eq!(code, 0, "the gate the session runs succeeds: {out}");
    assert!(!out.contains("not stamped"), "the session's own transcript is not tampering: {out}");
    assert_eq!(
        std::fs::read_to_string(&transcript).unwrap(),
        "the session so far\noutside the sandbox: one more turn\n",
        "the appended bytes survive: the watch must not rewrite the session's transcript"
    );
    let r = report(&root, &a);
    assert_eq!(r["ok"], true, "the session is accepted: {r}");
    assert!(!says(&r, "tamper"), "appending to the session's own transcript is not tampering: {r}");
    assert_eq!(r["phase"], "implementer", "{r}");
}

/// SYR-031: a change to another run's state under se/.runs while the session's
/// gate runs is a change gate-time code could have made: the session fails as
/// tampering and the other run's state is restored.
#[test]
fn test_SYR_031_a_change_to_another_runs_state_while_the_gate_runs_fails_the_session() {
    let root = project(1);
    // Another task's session state, as a second task's run leaves it.
    let b = step(&root, "TSK-002");
    assert_eq!(b["role"], "test-engineer", "{b}");
    let other = root.join("se/.runs/TSK-002/state.json");
    let original = std::fs::read_to_string(&other).unwrap();
    let a = step(&root, "TSK-001");
    write(&root, TPATH, TEST);
    let before = order(&root).len();
    let mut gate = session_gate(&root, &a);
    wait_started(&root, before, &mut gate, "the session gate");
    let mut st: Value = serde_json::from_str(&original).unwrap();
    st["seq"] = Value::from(999);
    std::fs::write(&other, st.to_string()).unwrap();
    let (code, out) = finish(gate, "the session gate");
    assert_ne!(code, 0, "the changed state makes the gate's results not evidence: {out}");
    assert!(out.contains("not stamped"), "the change is reported: {out}");
    assert_eq!(std::fs::read_to_string(&other).unwrap(), original, "the other run's state is restored");
    let r = report(&root, &a);
    assert_eq!(r["ok"], false, "the session is failed as tampering: {r}");
    assert!(says(&r, "tamper"), "the report names the tampering: {r}");
}

/// SYR-031: changes to se/requirements.md, .git/config and .git/hooks while
/// the session's gate runs are changes gate-time code could have made: the
/// session fails as tampering and every file is restored.
#[test]
fn test_SYR_031_changes_to_se_and_git_configuration_while_the_gate_runs_fail_the_session() {
    let root = project(1);
    let a = step(&root, "TSK-001");
    write(&root, TPATH, TEST);
    let config = read(&root, ".git/config");
    let hook = root.join(".git/hooks/pre-commit");
    let before = order(&root).len();
    let mut gate = session_gate(&root, &a);
    wait_started(&root, before, &mut gate, "the session gate");
    append(&root.join("se/requirements.md"), "\ntampered while the gate ran\n");
    append(&root.join(".git/config"), "\n# tampered while the gate ran\n");
    std::fs::write(&hook, "#!/bin/sh\nexit 0\n").unwrap();
    let (code, out) = finish(gate, "the session gate");
    assert_ne!(code, 0, "results from a gate that changed se/ are not evidence: {out}");
    assert!(out.contains("not stamped"), "the change is reported: {out}");
    assert_eq!(read(&root, "se/requirements.md"), ITEMS, "se/requirements.md is restored");
    assert_eq!(read(&root, ".git/config"), config, ".git/config is restored");
    assert!(!hook.exists(), "the new hook is removed");
    let r = report(&root, &a);
    assert_eq!(r["ok"], false, "the session is failed as tampering: {r}");
    assert!(says(&r, "tamper"), "the report names the tampering: {r}");
}

/// SYR-031: se stamps this gate's results while it runs, so a change in that
/// results directory is not a change gate-time code made: the session is not
/// failed as tampering and nothing there is restored.
#[test]
fn test_SYR_031_results_se_stamps_while_the_gate_runs_are_not_tampering() {
    let root = project(1);
    let a = step(&root, "TSK-001");
    write(&root, TPATH, TEST);
    let results = root.join("se/.results/fast");
    let before = order(&root).len();
    let mut gate = session_gate(&root, &a);
    wait_started(&root, before, &mut gate, "the session gate");
    std::fs::create_dir_all(&results).unwrap();
    std::fs::write(results.join("stamped-by-se.txt"), "results se writes during the gate\n").unwrap();
    let (code, out) = finish(gate, "the session gate");
    assert_eq!(code, 0, "the gate the session runs succeeds: {out}");
    assert!(!out.contains("not stamped"), "the results se writes during the gate are not tampering: {out}");
    assert!(results.join("stamped-by-se.txt").is_file(), "nothing in the results se stamps is restored");
    let r = report(&root, &a);
    assert_eq!(r["ok"], true, "the session is accepted: {r}");
    assert!(!says(&r, "tamper"), "changes in the results se stamps are not tampering: {r}");
}

/// SYR-031: a results directory se does not write during this gate is any
/// other file under se/, so a change there fails the session and is restored.
#[test]
fn test_SYR_031_a_change_to_a_results_directory_se_does_not_stamp_is_tampering() {
    let root = project(1);
    let a = step(&root, "TSK-001");
    write(&root, TPATH, TEST);
    let other = root.join("se/.results/test");
    let before = order(&root).len();
    let mut gate = session_gate(&root, &a);
    wait_started(&root, before, &mut gate, "the session gate");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join("outside.txt"), "written while the fast gate ran\n").unwrap();
    let (code, out) = finish(gate, "the session gate");
    assert_ne!(code, 0, "a change outside the results se stamps is tampering: {out}");
    assert!(out.contains("not stamped"), "the change is reported: {out}");
    assert!(!other.join("outside.txt").exists(), "the file is restored");
    let r = report(&root, &a);
    assert_eq!(r["ok"], false, "the session is failed as tampering: {r}");
    assert!(says(&r, "tamper"), "the report names the tampering: {r}");
}

/// SYR-031: two `se gate fast` processes started together in one project, with
/// the same session's SE_ACTION, run one after the other: both finish, neither
/// is failed as tampering because of the other, and the session's report is
/// accepted.
#[test]
fn test_SYR_031_two_gates_started_together_run_one_after_the_other() {
    let root = project(3);
    let a = step(&root, "TSK-001");
    write(&root, TPATH, TEST);
    let before = order(&root).len();
    let mut first = session_gate(&root, &a);
    wait_started(&root, before, &mut first, "the first gate");
    let second = session_gate(&root, &a);
    let (c1, o1) = finish(first, "the first gate");
    let (c2, o2) = finish(second, "the second gate");
    assert_eq!(c1, 0, "the first gate finishes and is stamped: {o1}");
    assert_eq!(c2, 0, "the second gate finishes and is stamped: {o2}");
    let l = order(&root);
    assert!(l.len() >= 4, "both gates ran their script: {l:?}");
    for (i, pair) in l.chunks(2).enumerate() {
        assert_eq!(pair.join(" "), "start end", "gate {} runs alone; two gates never run at once: {l:?}", i + 1);
    }
    let r = report(&root, &a);
    assert_eq!(r["ok"], true, "the session's report is accepted: {r}");
    assert!(!says(&r, "tamper"), "neither gate is failed as tampering because of the other: {r}");
    assert_eq!(r["phase"], "implementer", "{r}");
}
