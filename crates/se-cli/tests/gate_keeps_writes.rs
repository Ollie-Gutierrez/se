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

fn start_gate(root: &Path, mode: &str) -> Child {
    se(root, &["gate", mode]).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap()
}

fn wait_started(root: &Path, child: &mut Child) {
    let deadline = Instant::now() + Duration::from_secs(60);
    while order(root) == 0 {
        assert!(Instant::now() < deadline, "gate never started its script");
        assert!(child.try_wait().unwrap().is_none(), "gate exited before its script ran");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn finish(mut child: Child) -> (i32, String) {
    let deadline = Instant::now() + Duration::from_secs(90);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() > deadline {
            let _ = child.kill();
            panic!("gate did not finish");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let out = child.wait_with_output().unwrap();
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
    let run_id = a["run_id"].as_str().unwrap_or("TSK-001").to_owned();
    let (code, out) = finish(g);
    assert_eq!(code, 0, "the owner's gate is not failed because of step's writes: {out}");
    assert!(!out.contains("not stamped"), "its results are stamped: {out}");
    let run = root.join("se/.runs").join("TSK-001");
    assert!(run.join("state.json").is_file(), "state.json survives the gate: {out}");
    let n = std::fs::read_dir(root.join("se/.runs")).map(|d| d.count()).unwrap_or(0);
    assert!(n > 0, "run state exists under se/.runs");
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
    let mut c = se(root, &["report", run["run_id"].as_str().unwrap(), "--json"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    while !started(c.id()) {
        assert!(Instant::now() < deadline, "the report's gate never started");
        assert!(c.try_wait().unwrap().is_none(), "the report ended before its gate ran");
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
