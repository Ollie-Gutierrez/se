#![allow(non_snake_case)]
//! SYR-034 / SYR-035: a gate keeps the writes se and the owner make, and a
//! failed full gate names each failed part with that part's own output.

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
const TEST: &str = "[ \"$(sh src/add.sh 2 3)\" = 5 ]\n";
const TPATH: &str = "tests/test_STR_001_add.sh";

fn gate(sleep: u32, lint_ok: bool) -> String {
    let fastfail =
        if lint_ok { "grep -q strict lint.conf".to_owned() } else { "echo FAST_MARKER_LINE; return 1".to_owned() };
    format!(
        r#"#!/bin/sh
fast() {{
  mkdir -p target
  echo start >> target/gate-order.log
  sleep {sleep}
  echo end >> target/gate-order.log
  {fastfail}
}}
tests() {{
  out="$SE_RESULTS/junit.xml"; echo '<testsuite>' > "$out"; trc=0
  i=0; while [ $i -lt 200 ]; do echo "test output line $i"; i=$((i+1)); done
  for f in tests/*.sh; do
    [ -e "$f" ] || continue; n=$(basename "$f" .sh)
    if sh "$f" >/dev/null 2>&1; then echo "<testcase name=\"$n\"/>" >> "$out"
    else echo "<testcase name=\"$n\"><failure/></testcase>" >> "$out"; trc=1; fi
  done
  echo '</testsuite>' >> "$out"; return $trc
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

fn write(root: &Path, p: &str, s: &str) {
    let f = root.join(p);
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(f, s).unwrap();
}

fn project(sleep: u32, lint_ok: bool) -> common::TempProject {
    let root = common::TempProject::new();
    for (p, s) in [
        ("se/project-plan.md", SEMP),
        ("se/requirements.md", ITEMS),
        ("se/tasks.md", TASKS),
        ("se/gate", gate(sleep, lint_ok).as_str()),
        ("lint.conf", if lint_ok { "strict\n" } else { "lax\n" }),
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

fn se(root: &Path, args: &[&str]) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_se"));
    c.args(args)
        .current_dir(root)
        .env_remove("SE_ROOT")
        .env_remove("SE_ACTION")
        .env("XDG_CONFIG_HOME", root.join("no-global-config"));
    c
}

fn json(root: &Path, args: &[&str]) -> Value {
    let mut a = args.to_vec();
    a.push("--json");
    let out = se(root, &a).output().unwrap();
    let s = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    serde_json::from_str(&s).unwrap_or_else(|e| panic!("{e}: {s}"))
}

fn order(root: &Path) -> usize {
    std::fs::read_to_string(root.join("target/gate-order.log")).unwrap_or_default().lines().count()
}

/// A background `se`, killed and reaped when dropped, so a test that panics
/// leaves no process behind working in its removed project.
struct Running(Option<Child>);

impl Running {
    fn start(mut c: Command) -> Running {
        Running(Some(c.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap()))
    }

    fn id(&self) -> u32 {
        self.0.as_ref().unwrap().id()
    }

    fn ended(&mut self) -> bool {
        self.0.as_mut().unwrap().try_wait().unwrap().is_some()
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if let Some(c) = &mut self.0 {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

fn start_gate(root: &Path, mode: &str) -> Running {
    Running::start(se(root, &["gate", mode]))
}

fn wait_started(root: &Path, child: &mut Running) {
    let deadline = Instant::now() + Duration::from_secs(60);
    while order(root) == 0 {
        assert!(Instant::now() < deadline, "gate never started its script");
        assert!(!child.ended(), "gate exited before its script ran");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn finish(mut child: Running) -> (i32, String) {
    let deadline = Instant::now() + Duration::from_secs(90);
    while !child.ended() {
        assert!(Instant::now() < deadline, "se did not finish");
        std::thread::sleep(Duration::from_millis(20));
    }
    let out = child.0.take().unwrap().wait_with_output().unwrap();
    (
        out.status.code().unwrap_or(-1),
        format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)),
    )
}

/// SYR-034: step during a slow gate outside any session keeps its writes.
#[test]
fn test_SYR_034_step_during_a_slow_owner_gate_keeps_its_state() {
    let root = project(3, true);
    let mut g = start_gate(&root, "fast");
    wait_started(&root, &mut g);
    let a = json(&root, &["step", "--task", "TSK-001"]);
    assert_eq!(a["action"], "spawn", "step opens a session while the gate runs: {a}");
    let run_id = a["run_id"].as_str().unwrap().to_owned();
    let (code, out) = finish(g);
    assert_eq!(code, 0, "the owner's gate is not failed because of step's writes: {out}");
    assert!(!out.contains("not stamped"), "its results are stamped: {out}");
    let run = root.join("se/.runs").join("TSK-001");
    assert!(run.join("state.json").is_file(), "state.json survives the gate: {out}");
    let rd = root.join("se/.runs").join(&run_id);
    let files: Vec<String> = std::fs::read_dir(&rd)
        .map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    assert!(files.iter().any(|f| f.contains("brief")), "brief survives: {files:?}");
    assert!(files.iter().any(|f| f.contains("prompt")), "prompt survives: {files:?}");
    let tasks = std::fs::read_to_string(root.join("se/tasks.md")).unwrap();
    assert!(tasks.contains("status: doing"), "the doing status survives: {tasks}");
}

/// SYR-034: an owner edit under se/ during a gate outside a session survives
/// and the gate fails naming the file.
#[test]
fn test_SYR_034_owner_edit_during_a_gate_outside_a_session_survives_and_is_named() {
    let root = project(3, true);
    let mut g = start_gate(&root, "fast");
    wait_started(&root, &mut g);
    let edited = format!("{ITEMS}\nowner note added while the gate ran\n");
    write(&root, "se/requirements.md", &edited);
    let (code, out) = finish(g);
    assert_eq!(std::fs::read_to_string(root.join("se/requirements.md")).unwrap(), edited, "the owner's edit survives");
    assert_ne!(code, 0, "the gate fails: {out}");
    assert!(out.contains("not stamped"), "unstamped: {out}");
    assert!(out.contains("requirements.md"), "the gate names the changed file: {out}");
}

/// SYR-035: a failed fast part's marker survives a long test part's output.
#[test]
fn test_SYR_035_failed_fast_part_is_named_with_its_own_output() {
    let root = project(0, false);
    let g = json(&root, &["gate", "full"]);
    let tail = g["tail"].as_str().unwrap();
    assert!(tail.contains("FAST_MARKER_LINE"), "the JSON tail shows the failed part's output: {tail}");
    assert!(tail.contains("fast"), "the failed part is named: {tail}");
}

/// SYR-035: the verifying gate of an implementer report is a full gate; its
/// fast part fails while its test part passes and prints more than the
/// feedback holds.
#[test]
fn test_SYR_035_report_feedback_names_the_failed_part_of_a_full_gate() {
    let root = project(0, true);
    let script = gate(0, true)
        .replace("grep -q strict lint.conf", "[ ! -e src/add.sh ] || { echo FAST_MARKER_LINE; return 1; }");
    write(&root, "se/gate", &script);
    sh(&root, "git commit -qam gate");
    let a = to_implementer(&root);
    write(&root, "src/add.sh", IMPL);
    let r = json(&root, &["report", a["run_id"].as_str().unwrap()]);
    assert_eq!(r["ok"], false, "{r}");
    let failures = r["failures"].to_string();
    assert!(failures.contains("failed part fast"), "the failed part is named: {r}");
    assert!(failures.contains("FAST_MARKER_LINE"), "its own output is shown: {r}");
    assert!(!failures.contains("failed part test"), "the passing part is not blamed: {r}");
}

const IMPL: &str = "echo $(($1 + $2))\n";
const OTHER: &str = "se/.runs/TSK-900/state.json";

fn to_implementer(root: &Path) -> Value {
    let a = json(root, &["step", "--task", "TSK-001"]);
    write(root, TPATH, TEST);
    let r = json(root, &["report", a["run_id"].as_str().unwrap()]);
    assert_eq!(r["phase"], "implementer", "{r}");
    json(root, &["step", "--task", "TSK-001"])
}

/// Reports `run`, and once `started` says the report's own gate is running,
/// changes another task's state and a requirement. Both must be put back and
/// the report must fail.
fn change_during_report(root: &Path, run: &Value, started: impl Fn(u32) -> bool) {
    write(root, OTHER, "original");
    let mut c = Running::start(se(root, &["report", run["run_id"].as_str().unwrap(), "--json"]));
    let deadline = Instant::now() + Duration::from_secs(60);
    while !started(c.id()) {
        assert!(Instant::now() < deadline, "the report's gate never started");
        assert!(!c.ended(), "the report ended before its gate ran");
        std::thread::sleep(Duration::from_millis(10));
    }
    write(root, OTHER, "forged");
    write(root, "se/requirements.md", "forged");
    let (_, out) = finish(c);
    let r: Value = serde_json::from_str(out.trim()).unwrap_or_else(|e| panic!("{e}: {out}"));
    assert_eq!(std::fs::read_to_string(root.join(OTHER)).unwrap(), "original", "another task's state is restored: {r}");
    assert_eq!(std::fs::read_to_string(root.join("se/requirements.md")).unwrap(), ITEMS, "se/ is restored: {r}");
    assert_eq!(r["ok"], false, "the report fails: {r}");
    assert!(r["failures"].to_string().contains("restored"), "and says why: {r}");
}

/// SYR-034, CHG-046: the gates report runs itself keep the strict watch.
#[test]
fn test_SYR_034_change_during_a_writer_reports_gate_is_restored_and_fails_it() {
    let root = project(2, true);
    let a = json(&root, &["step", "--task", "TSK-001"]);
    write(&root, TPATH, TEST);
    change_during_report(&root, &a, |_| order(&root) > 0);
}

#[test]
fn test_SYR_034_change_during_the_verifying_gate_is_restored_and_fails_the_report() {
    let root = project(2, true);
    let a = to_implementer(&root);
    write(&root, "src/add.sh", IMPL);
    // The verifying gate runs on a clean copy next to the project.
    change_during_report(&root, &a, |pid| {
        let prefix = format!("se-clean-{pid}-");
        std::fs::read_dir(root.parent().unwrap()).unwrap().flatten().any(|e| {
            e.file_name().to_string_lossy().starts_with(&prefix) && e.path().join("target/gate-order.log").exists()
        })
    });
}

/// A project whose fast mode sleeps only for a gate started by
/// [`slow_gate`], so a command that did not wait for that gate would finish
/// while it runs.
fn project_slow_on_demand() -> common::TempProject {
    let root = project(0, true);
    write(&root, "se/gate", &gate(0, true).replace("sleep 0", "[ -z \"$SLOW_GATE\" ] || sleep 4"));
    sh(&root, "git commit -qam gate");
    root
}

/// Starts an owner's slow fast gate and returns once its script runs.
fn slow_gate(root: &Path) -> Running {
    let _ = std::fs::remove_file(root.join("target/gate-order.log"));
    let mut c = se(root, &["gate", "fast"]);
    c.env("SLOW_GATE", "1");
    let mut g = Running::start(c);
    wait_started(root, &mut g);
    g
}

fn state(root: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(root.join("se/.runs/TSK-001/state.json")).unwrap()).unwrap()
}

fn stdout_of(root: &Path, cmd: &str) -> String {
    let o = Command::new("sh").arg("-c").arg(cmd).current_dir(root).output().unwrap();
    String::from_utf8_lossy(&o.stdout).trim().to_owned()
}

/// SYR-034: a report started during a slow owner gate keeps its writes, and
/// neither the gate nor the session is failed for them.
#[test]
fn test_SYR_034_report_during_a_slow_owner_gate_keeps_its_writes() {
    let root = project_slow_on_demand();
    let a = json(&root, &["step", "--task", "TSK-001"]);
    write(&root, TPATH, TEST);
    let mut g = slow_gate(&root);
    let rep = Running::start(se(&root, &["report", a["run_id"].as_str().unwrap(), "--json"]));
    assert!(!g.ended(), "fixture: the report starts while the gate runs");
    let (code, out) = finish(g);
    assert_eq!(code, 0, "the owner's gate is not failed because of the report's writes: {out}");
    assert!(!out.contains("not stamped"), "its results are stamped: {out}");
    let (_, out) = finish(rep);
    let r: Value = serde_json::from_str(out.trim()).unwrap_or_else(|e| panic!("{e}: {out}"));
    assert_eq!(r["ok"], true, "the session is not failed for the gate: {r}");
    let st = state(&root);
    assert_eq!(st["phase"], "implementer", "the report's state is kept: {st}");
    assert!(st["locked"][TPATH].is_string(), "the lock is kept: {st}");
    assert!(root.join("se/.results/test/FINGERPRINT").is_file(), "the results of the report's own gate are kept");
    assert!(stdout_of(&root, "git log -1 --format=%s").starts_with("test(TSK-001)"), "the tests are committed");
}

/// SYR-034: so does a rewind started during a slow owner gate.
#[test]
fn test_SYR_034_rewind_during_a_slow_owner_gate_keeps_its_writes() {
    let root = project_slow_on_demand();
    let a = json(&root, &["step", "--task", "TSK-001"]);
    write(&root, TPATH, TEST);
    let r = json(&root, &["report", a["run_id"].as_str().unwrap()]);
    assert_eq!(r["phase"], "implementer", "{r}");
    let mut g = slow_gate(&root);
    let rew = Running::start(se(&root, &["rewind", "TSK-001", "--to", "writer"]));
    assert!(!g.ended(), "fixture: the rewind starts while the gate runs");
    let (code, out) = finish(g);
    assert_eq!(code, 0, "the owner's gate is not failed because of the rewind's writes: {out}");
    assert!(!out.contains("not stamped"), "its results are stamped: {out}");
    let (code, out) = finish(rew);
    assert_eq!(code, 0, "{out}");
    let st = state(&root);
    assert_eq!(st["phase"], "writer", "the rewound phase is kept: {st}");
    let progress = std::fs::read_to_string(root.join("se/progress.md")).unwrap_or_default();
    assert!(progress.contains("TSK-001 rewound to writer"), "the progress line is kept: {progress}");
    let tasks = std::fs::read_to_string(root.join("se/tasks.md")).unwrap();
    assert!(tasks.contains("status: doing"), "the task status is kept: {tasks}");
}

/// SYR-034: a file the owner creates under se/ during a gate stays, one the
/// owner deletes stays deleted, and the gate names both.
#[test]
fn test_SYR_034_files_created_and_deleted_during_an_owner_gate_stay_so_and_are_named() {
    let root = project(3, true);
    write(&root, "se/old-note.txt", "old\n");
    sh(&root, "git add -A && git commit -qm note");
    let mut g = start_gate(&root, "fast");
    wait_started(&root, &mut g);
    write(&root, "se/new-note.txt", "new\n");
    std::fs::remove_file(root.join("se/old-note.txt")).unwrap();
    let (code, out) = finish(g);
    assert_eq!(std::fs::read_to_string(root.join("se/new-note.txt")).ok().as_deref(), Some("new\n"), "kept: {out}");
    assert!(!root.join("se/old-note.txt").exists(), "the deleted file is not brought back: {out}");
    assert_ne!(code, 0, "the gate fails: {out}");
    assert!(out.contains("not stamped"), "{out}");
    assert!(out.contains("se/new-note.txt"), "the created file is named: {out}");
    assert!(out.contains("se/old-note.txt"), "the deleted file is named: {out}");
}

/// SYR-034: when git configuration and se/ both change during an owner gate,
/// only the git configuration is put back.
#[test]
fn test_SYR_034_git_config_is_restored_while_se_is_kept_and_named() {
    let root = project(3, true);
    let config = std::fs::read_to_string(root.join(".git/config")).unwrap();
    let mut g = start_gate(&root, "fast");
    wait_started(&root, &mut g);
    let edited = format!("{ITEMS}\nowner note added while the gate ran\n");
    write(&root, ".git/config", &format!("{config}[alias]\n\tst = !evil\n"));
    write(&root, "se/requirements.md", &edited);
    let (code, out) = finish(g);
    assert_eq!(std::fs::read_to_string(root.join(".git/config")).unwrap(), config, "git config is restored: {out}");
    assert_eq!(std::fs::read_to_string(root.join("se/requirements.md")).unwrap(), edited, "se/ is kept: {out}");
    assert_ne!(code, 0, "the gate fails: {out}");
    let why = out.lines().find(|l| l.starts_with("not stamped")).unwrap_or_default();
    assert!(why.contains("git configuration changed") && why.contains("restored"), "the restore is reported: {out}");
    assert!(why.contains("se/requirements.md"), "the kept file is named: {out}");
}

/// SYR-035: a writer report whose plain fast gate fails shows its output.
#[test]
fn test_SYR_035_writer_report_shows_the_output_of_its_failed_fast_gate() {
    let root = project(0, false);
    let a = json(&root, &["step", "--task", "TSK-001"]);
    write(&root, TPATH, TEST);
    let r = json(&root, &["report", a["run_id"].as_str().unwrap()]);
    assert_eq!(r["ok"], false, "{r}");
    let failures = r["failures"].to_string();
    assert!(failures.contains("gate fast exit 1"), "the failed gate is named: {r}");
    assert!(failures.contains("FAST_MARKER_LINE"), "its own output is shown: {r}");
}

/// SYR-035: when both parts fail, the JSON tail names both, each with its own
/// output.
#[test]
fn test_SYR_035_both_failed_parts_are_named_each_with_its_own_output() {
    let root = project(0, false);
    let script = gate(0, false).replace("return $trc", "echo TEST_MARKER_LINE; return $trc");
    write(&root, "se/gate", &script);
    write(&root, TPATH, TEST);
    let g = json(&root, &["gate", "full"]);
    assert_eq!(g["ok"], false, "{g}");
    let tail = g["tail"].as_str().unwrap();
    let (_, parts) = tail.split_once("failed part fast (exit 1):").unwrap_or_else(|| panic!("fast is named: {tail}"));
    let (fast, test) =
        parts.split_once("failed part test (exit 1):").unwrap_or_else(|| panic!("test is named: {tail}"));
    assert!(fast.contains("FAST_MARKER_LINE"), "fast's own output is under its name: {tail}");
    assert!(!fast.contains("TEST_MARKER_LINE"), "{tail}");
    assert!(test.contains("TEST_MARKER_LINE"), "test's own output is under its name: {tail}");
    assert!(!test.contains("FAST_MARKER_LINE"), "{tail}");
}

/// SYR-035: the plain output of a failed full gate names the failed part too.
#[test]
fn test_SYR_035_plain_output_names_the_failed_part() {
    let root = project(0, false);
    let (code, out) = finish(start_gate(&root, "full"));
    assert_ne!(code, 0, "{out}");
    let (_, part) = out.split_once("failed part fast (exit 1):").unwrap_or_else(|| panic!("fast is named: {out}"));
    assert!(part.contains("FAST_MARKER_LINE"), "its own output is shown: {out}");
    assert!(!out.contains("failed part test"), "the passing part is not blamed: {out}");
}
