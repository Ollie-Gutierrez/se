#![allow(non_snake_case)]
//! SYR-028 / CHG-034: the owner rewinds a task with `se rewind TASK --to
//! writer|implementer|review [--relock]`, under change control. A blocked task
//! comes back to a phase with its reason, run and failure counters cleared and
//! is recorded in the task log and se/progress.md; a changed locked test is
//! re-locked only when an approved CHG committed after the lock names it;
//! review is re-entered only on the tree the verifying gate passed; and no
//! session may be running.

use serde_json::Value;
use std::path::Path;
use std::process::Command;

mod common;

const SEMP: &str = "# SEMP\n\n## Test paths\n\n- tests/**\n\n## Toolchain files\n\n- lint.conf\n";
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
const TASKS: &str = "# Tasks\n\n## TSK-001 Add\nsee: STR-001\nstatus: todo\nowns: src/add.sh\n";
const GATE: &str = r#"#!/bin/sh
fast() { grep -q strict lint.conf; }
tests() {
  out="$SE_RESULTS/junit.xml"; echo '<testsuite>' > "$out"; trc=0
  for f in tests/*.sh; do
    [ -e "$f" ] || continue; n=$(basename "$f" .sh)
    if sh "$f" >/dev/null 2>&1; then echo "<testcase name=\"$n\"/>" >> "$out"
    else echo "<testcase name=\"$n\"><failure/></testcase>" >> "$out"; trc=1; fi
  done
  echo '</testsuite>' >> "$out"; return $trc
}
case $1 in
  fast) fast ;;
  test) tests ;;
  full) rc=0; fast || rc=1; tests || rc=1; exit $rc ;;
  mutate) exit 0 ;;
esac
"#;
const TEST: &str = "[ \"$(sh src/add.sh 2 3)\" = 5 ]\n";
/// The locked test after the owner reworded it (still a correct assertion).
const TEST_EDITED: &str = "[ \"$(sh src/add.sh 2 3)\" = 5 ] # reworded\n";
const IMPL: &str = "echo $(($1 + $2))\n";
const BAD: &str = "echo 0\n";
const TPATH: &str = "tests/test_STR_001_add.sh";

fn sh(root: &Path, cmd: &str) {
    assert!(Command::new("sh").arg("-c").arg(cmd).current_dir(root).status().unwrap().success(), "{cmd}");
}

/// Runs the `se` binary, with `SE_ACTION` naming a session when given.
fn se(root: &Path, args: &[&str], action: Option<&Path>) -> (i32, String) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_se"));
    cmd.args(args).current_dir(root).env_remove("SE_ROOT").env("XDG_CONFIG_HOME", root.join("no-global-config"));
    if let Some(f) = action {
        cmd.env("SE_ACTION", f);
    } else {
        cmd.env_remove("SE_ACTION");
    }
    let out = cmd.output().unwrap();
    (
        out.status.code().unwrap_or(-1),
        format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)),
    )
}

/// Runs `se rewind TASK --to PHASE` (with `--relock` when asked).
fn rewind(root: &Path, task: &str, to: &str, relock: bool, action: Option<&Path>) -> (i32, String) {
    let mut args: Vec<&str> = vec!["rewind", task, "--to", to];
    if relock {
        args.push("--relock");
    }
    se(root, &args, action)
}

fn json(root: &Path, args: &[&str]) -> Value {
    let mut a = args.to_vec();
    a.push("--json");
    let (_, out) = se(root, &a, None);
    serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"))
}

fn write(root: &Path, p: &str, s: &str) {
    let f = root.join(p);
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(f, s).unwrap();
}

fn read(root: &Path, p: &str) -> String {
    std::fs::read_to_string(root.join(p)).unwrap_or_default()
}

/// The persisted task state, `se/.runs/<TSK>/state.json`.
fn state(root: &Path, task: &str) -> Value {
    serde_json::from_str(&read(root, &format!("se/.runs/{task}/state.json"))).unwrap()
}

/// The task-log entries added after the first `n`, joined by newlines.
fn log_tail(st: &Value, n: usize) -> String {
    let entries = st["log"].as_array().cloned().unwrap_or_default();
    entries.iter().skip(n).filter_map(Value::as_str).collect::<Vec<&str>>().join("\n")
}

fn blob(root: &Path, p: &str) -> String {
    String::from_utf8_lossy(
        &Command::new("git").args(["hash-object", "--", p]).current_dir(root).output().unwrap().stdout,
    )
    .trim()
    .to_owned()
}

fn project(_name: &str) -> common::TempProject {
    let root = common::TempProject::new();
    std::fs::create_dir_all(root.join("se")).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    for (p, s) in [
        ("se/project-plan.md", SEMP),
        ("se/requirements.md", ITEMS),
        ("se/tasks.md", TASKS),
        ("se/gate", GATE),
        ("lint.conf", "strict\n"),
        (".gitignore", "se/.results/\nse/.runs/\n"),
    ] {
        std::fs::write(root.join(p), s).unwrap();
    }
    sh(
        &root,
        "chmod +x se/gate && git init -q && git config user.name t && git config user.email t@t && git add -A && git commit -qm init",
    );
    root
}

/// The writer locks its test; the task sits at the implementer phase.
fn at_implementer(name: &str) -> common::TempProject {
    let root = project(name);
    let a = json(&root, &["step", "--task", "TSK-001"]);
    write(&root, TPATH, TEST);
    let r = json(&root, &["report", a["run_id"].as_str().unwrap()]);
    assert_eq!(r["ok"], true, "the writer must lock its test: {r}");
    assert_eq!(state(&root, "TSK-001")["phase"], "implementer");
    root
}

/// The implementer fails twice, so the task is blocked with a reason.
fn blocked_at_implementer(name: &str) -> common::TempProject {
    let root = at_implementer(name);
    for i in 0..2 {
        let a = json(&root, &["step", "--task", "TSK-001"]);
        assert_eq!(a["role"], "implementer", "attempt {}: {a}", i + 1);
        write(&root, "src/add.sh", BAD);
        let r = json(&root, &["report", a["run_id"].as_str().unwrap()]);
        assert_eq!(r["ok"], false, "attempt {} must fail: {r}", i + 1);
    }
    let st = state(&root, "TSK-001");
    assert_eq!(st["phase"], "blocked", "{st}");
    assert!(st["reason"].is_string(), "the blocked reason is recorded: {st}");
    assert!(read(&root, "se/tasks.md").contains("status: blocked"), "the task is blocked in se/tasks.md");
    root
}

/// The writer fails twice before any test is accepted; the task is blocked.
fn blocked_at_writer(name: &str) -> common::TempProject {
    let root = project(name);
    for i in 0..2 {
        let a = json(&root, &["step", "--task", "TSK-001"]);
        assert_eq!(a["role"], "test-engineer", "attempt {}: {a}", i + 1);
        // The writer writes no test, so its report fails.
        let r = json(&root, &["report", a["run_id"].as_str().unwrap()]);
        assert_eq!(r["ok"], false, "attempt {} must fail: {r}", i + 1);
    }
    let st = state(&root, "TSK-001");
    assert_eq!(st["phase"], "blocked", "{st}");
    assert_eq!(st["writer_failures"].as_u64(), Some(2), "{st}");
    root
}

/// The implementer passes the verifying gate; the task awaits review.
fn at_review(name: &str) -> common::TempProject {
    let root = at_implementer(name);
    let a = json(&root, &["step", "--task", "TSK-001"]);
    assert_eq!(a["role"], "implementer", "{a}");
    write(&root, "src/add.sh", IMPL);
    let r = json(&root, &["report", a["run_id"].as_str().unwrap()]);
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(state(&root, "TSK-001")["phase"], "review");
    root
}

#[test]
fn test_SYR_028_blocked_task_rewound_to_implementer_spawns_an_implementer() {
    let root = blocked_at_implementer("spawn");
    let before = state(&root, "TSK-001");
    let n = before["log"].as_array().map(Vec::len).unwrap_or(0);
    let (code, out) = rewind(&root, "TSK-001", "implementer", false, None);
    assert_eq!(code, 0, "the owner can rewind a blocked task: {out}");
    let st = state(&root, "TSK-001");
    assert_eq!(st["phase"], "implementer", "the task is back at the implementer phase: {st}");
    assert!(st["reason"].is_null(), "the blocked reason is cleared: {st}");
    assert!(st["run"].is_null(), "no run is left behind: {st}");
    assert_eq!(st["impl_failures"].as_u64(), Some(0), "the target phase's failure counter is cleared: {st}");
    assert!(read(&root, "se/tasks.md").contains("status: doing"), "the task is doing again");
    assert!(
        log_tail(&st, n).to_lowercase().contains("implementer"),
        "the task log records the rewind naming the target phase: {st}"
    );
    let prog = read(&root, "se/progress.md");
    assert!(prog.contains("TSK-001"), "se/progress.md records the rewind: {prog}");
    assert!(prog.to_lowercase().contains("implementer"), "the progress line names the target phase: {prog}");
    let a = json(&root, &["step", "--task", "TSK-001"]);
    assert_eq!(a["action"], "spawn", "{a}");
    assert_eq!(a["role"], "implementer", "the rewound task runs an implementer session: {a}");
}

#[test]
fn test_SYR_028_rewind_to_writer_returns_the_task_to_the_writer() {
    let root = blocked_at_writer("writer");
    let before = state(&root, "TSK-001");
    let n = before["log"].as_array().map(Vec::len).unwrap_or(0);
    let (code, out) = rewind(&root, "TSK-001", "writer", false, None);
    assert_eq!(code, 0, "{out}");
    let st = state(&root, "TSK-001");
    assert_eq!(st["phase"], "writer", "the task is back at the writer phase: {st}");
    assert!(st["reason"].is_null(), "the blocked reason is cleared: {st}");
    assert!(st["run"].is_null(), "no run is left behind: {st}");
    assert_eq!(st["writer_failures"].as_u64(), Some(0), "the target phase's failure counter is cleared: {st}");
    assert!(read(&root, "se/tasks.md").contains("status: doing"), "the task is doing again");
    assert!(
        log_tail(&st, n).to_lowercase().contains("writer"),
        "the task log records the rewind naming the target phase: {st}"
    );
    let prog = read(&root, "se/progress.md");
    assert!(prog.contains("TSK-001"), "se/progress.md records the rewind: {prog}");
    assert!(prog.to_lowercase().contains("writer"), "the progress line names the target phase: {prog}");
    let a = json(&root, &["step", "--task", "TSK-001"]);
    assert_eq!(a["role"], "test-engineer", "the rewound task runs a test writer session: {a}");
}

#[test]
fn test_SYR_028_relock_without_an_approved_chg_is_refused() {
    let root = at_review("relock-refused");
    let st0 = state(&root, "TSK-001");
    let old = st0["locked"][TPATH].as_str().unwrap().to_owned();
    // The owner reworded the locked test; no record authorises the change.
    write(&root, TPATH, TEST_EDITED);
    sh(&root, "git add -A && git commit -qm reword");
    assert_ne!(blob(&root, TPATH), old, "the test really changed");
    let (code, out) = rewind(&root, "TSK-001", "implementer", true, None);
    assert_ne!(code, 0, "relock with no CHG naming the test must be refused: {out}");
    assert!(out.contains(TPATH), "the refusal names the changed test: {out}");
    let st = state(&root, "TSK-001");
    assert_eq!(st["phase"], "review", "the rewind did not happen: {st}");
    assert_eq!(st["locked"][TPATH].as_str(), Some(old.as_str()), "the lock still covers the accepted test: {st}");
    // A CHG the owner has not approved does not authorise it either.
    let chg = format!("# Changes\n\n## CHG-001 Reword add test\nfrom: STR-001\n\nChange {TPATH}.\n");
    write(&root, "se/changes.md", &chg);
    sh(&root, "git add -A && git commit -qm chg");
    let (code, out) = rewind(&root, "TSK-001", "implementer", true, None);
    assert_ne!(code, 0, "an unapproved CHG must not authorise the relock: {out}");
    let st = state(&root, "TSK-001");
    assert_eq!(st["phase"], "review", "the rewind did not happen: {st}");
    assert_eq!(st["locked"][TPATH].as_str(), Some(old.as_str()), "the lock still covers the accepted test: {st}");
}

#[test]
fn test_SYR_028_relock_under_an_approved_chg_updates_the_lock() {
    let root = at_review("relock-chg");
    let st0 = state(&root, "TSK-001");
    let old = st0["locked"][TPATH].as_str().unwrap().to_owned();
    // The owner records an approved CHG naming the test, commits it after the
    // lock, and rewords the test.
    let chg = format!(
        "# Changes\n\n## CHG-001 Reword add test\nfrom: STR-001\napproved: yes: owner approved\n\nChange {TPATH}.\n"
    );
    write(&root, "se/changes.md", &chg);
    write(&root, TPATH, TEST_EDITED);
    sh(&root, "git add -A && git commit -qm chg");
    let now = blob(&root, TPATH);
    assert_ne!(now, old, "the test really changed");
    let (code, out) = rewind(&root, "TSK-001", "implementer", true, None);
    assert_eq!(code, 0, "a CHG the owner approved authorises the relock: {out}");
    let st = state(&root, "TSK-001");
    assert_eq!(st["phase"], "implementer", "the task is back at the implementer phase: {st}");
    assert_eq!(st["locked"][TPATH].as_str(), Some(now.as_str()), "the lock now covers the changed test: {st}");
    assert_eq!(read(&root, TPATH), TEST_EDITED, "the reworded test stands");
}

#[test]
fn test_SYR_028_rewind_to_review_after_a_code_change_is_refused() {
    let root = at_review("to-review");
    // The review passes, so the task is done on the tree the verifying gate passed.
    let a = json(&root, &["step", "--task", "TSK-001"]);
    assert_eq!(a["role"], "assessor", "{a}");
    let out_file = root.join("se/.runs").join(a["run_id"].as_str().unwrap()).join("final.txt");
    std::fs::write(&out_file, "Looks good.\nVERDICT: pass\n").unwrap();
    let r = json(&root, &["report", a["run_id"].as_str().unwrap(), "--output-file", out_file.to_str().unwrap()]);
    assert_eq!(r["phase"], "done", "{r}");
    let before = state(&root, "TSK-001");
    let n = before["log"].as_array().map(Vec::len).unwrap_or(0);
    // The code still equals that tree, so the owner may rewind to review.
    let (code, out) = rewind(&root, "TSK-001", "review", false, None);
    assert_eq!(code, 0, "rewind to review is allowed on the verified tree: {out}");
    let st = state(&root, "TSK-001");
    assert_eq!(st["phase"], "review", "the task is back at the review phase: {st}");
    assert!(read(&root, "se/tasks.md").contains("status: doing"), "the task is doing again");
    assert!(
        log_tail(&st, n).to_lowercase().contains("review"),
        "the task log records the rewind naming the target phase: {st}"
    );
    assert!(
        read(&root, "se/progress.md").to_lowercase().contains("review"),
        "the progress line names the target phase"
    );
    // The owner changes the code after the verifying gate passed.
    write(&root, "src/add.sh", &format!("{IMPL}# late\n"));
    let (code, out) = rewind(&root, "TSK-001", "review", false, None);
    assert_ne!(code, 0, "rewind to review must be refused on changed code: {out}");
    assert!(out.to_lowercase().contains("implementer"), "the owner is told to rewind to implementer instead: {out}");
    assert_eq!(state(&root, "TSK-001")["phase"], "review", "the rewind did not happen");
}

#[test]
fn test_SYR_028_rewind_is_refused_inside_a_session() {
    let root = at_implementer("session");
    // A run of the task is open: a session is running.
    let a = json(&root, &["step", "--task", "TSK-001"]);
    assert_eq!(a["role"], "implementer", "{a}");
    let (code, out) = rewind(&root, "TSK-001", "writer", false, None);
    assert_ne!(code, 0, "rewind must be refused while a session runs: {out}");
    let st = state(&root, "TSK-001");
    assert_eq!(st["phase"], "implementer", "the rewind did not happen: {st}");
    assert_eq!(st["run"]["id"], a["run_id"], "the running session is untouched: {st}");
    // SE_ACTION naming the running session: refused as well.
    // Its action file lives outside the project, where no snapshot sees it.
    let outside = common::TempProject::new();
    let action = outside.join("action.json");
    std::fs::write(&action, a.to_string()).unwrap();
    let (code, out) = rewind(&root, "TSK-001", "writer", false, Some(action.as_path()));
    assert_ne!(code, 0, "rewind is refused inside a session (SE_ACTION is set): {out}");
    let st = state(&root, "TSK-001");
    assert_eq!(st["phase"], "implementer", "the rewind did not happen: {st}");
    assert_eq!(st["run"]["id"], a["run_id"], "the running session is untouched: {st}");
    // Once the session is reported, the owner can rewind.
    write(&root, "src/add.sh", IMPL);
    let r = json(&root, &["report", a["run_id"].as_str().unwrap()]);
    assert_eq!(r["ok"], true, "{r}");
    let (code, out) = rewind(&root, "TSK-001", "implementer", false, None);
    assert_eq!(code, 0, "the owner can rewind once no session runs: {out}");
    assert_eq!(state(&root, "TSK-001")["phase"], "implementer");
}

#[test]
fn test_SYR_028_rewind_is_refused_while_a_run_of_the_task_is_open() {
    let root = at_implementer("open-run");
    let a = json(&root, &["step", "--task", "TSK-001"]);
    let run_id = a["run_id"].as_str().unwrap();
    let before = state(&root, "TSK-001");
    let progress = read(&root, "se/progress.md");
    // An owner's rewind, outside any session: only the open run stands in its way.
    for to in ["writer", "implementer", "review"] {
        let (code, out) = rewind(&root, "TSK-001", to, false, None);
        assert_ne!(code, 0, "rewind to {to} must be refused while a run is open: {out}");
        assert!(out.contains(run_id), "the refusal to rewind to {to} names the open run: {out}");
        assert!(out.contains("report it first"), "the owner is told what to do: {out}");
        assert_eq!(state(&root, "TSK-001"), before, "the task state is untouched by the rewind to {to}");
        assert_eq!(read(&root, "se/progress.md"), progress, "no rewind is recorded");
    }
    assert_eq!(json(&root, &["step", "--task", "TSK-001"])["run_id"], a["run_id"], "the run is still the current one");
}
