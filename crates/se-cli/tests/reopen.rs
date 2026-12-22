#![allow(non_snake_case)]
//! STR-049 / CHG-052: no work a changed baselined requirement invalidates
//! stays done. `se reopen` must leave each task that delivered the changed
//! item the way a new task stands: reading todo, saved at the phase a new
//! task would start in, with the open reason, failure counters, escalation,
//! verified tree cleared, and locks and session numbering kept. Finished work
//! still waiting for its commit is committed first and change tracking then
//! starts from the current tree; unfinished work stays tracked. The next step then
//! spawns its test writer again (not a done answer that starves the tasks
//! after it), an accepted test stays locked unless an approved CHG names it,
//! and a task with an open session refuses the reopening, naming the task,
//! before anything is written; inside a session the command is refused as
//! `se rewind` is.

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
/// The project's gate: `sh -n` as lint, every tests/*.sh as a JUnit test case.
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
/// The test the first round locks.
const TEST: &str = "[ \"$(sh src/add.sh 2 3)\" = 5 ]\n";
/// The test the changed requirement asks for.
const TEST2: &str = "[ \"$(sh src/add.sh 2 3)\" = 6 ]\n";
const IMPL: &str = "echo $(($1 + $2))\n";
/// The implementation the changed requirement asks for.
const IMPL2: &str = "echo $(($1 + $2 + 1))\n";
const SUB_TEST: &str = "[ \"$(sh src/sub.sh 5 3)\" = 2 ]\n";
const SUB_IMPL: &str = "echo $(($1 - $2))\n";
const BAD: &str = "echo 0\n";
const TPATH: &str = "tests/test_STR_001_add.sh";

/// The fake stream-json harness's agent: TSK-001's first round delivers the
/// baselined requirement; after the reopen it writes the changed test and the
/// redone implementation the changed requirement asks for. TSK-002 is the
/// later todo task the run must still reach.
const AGENT: &str = r#"task=$(basename "$(dirname "$(dirname "$SE_ACTION")")")
role=$(sed -n 's/.*"role":"\([a-z-]*\)".*/\1/p' "$SE_ACTION")
case $task in
  TSK-001) case $role in
    test-engineer) mkdir -p tests
      if grep -qF '= 5 ]' tests/test_STR_001_add.sh 2>/dev/null; then
        printf '[ "$(sh src/add.sh 2 3)" = 6 ]\n' > tests/test_STR_001_add.sh
      else
        printf '[ "$(sh src/add.sh 2 3)" = 5 ]\n' > tests/test_STR_001_add.sh
      fi ;;
    implementer) if grep -qF '= 6 ]' tests/test_STR_001_add.sh 2>/dev/null; then
        printf 'echo $(($1 + $2 + 1))\n' > src/add.sh
      else
        printf 'echo $(($1 + $2))\n' > src/add.sh
      fi ;;
    assessor) printf '{"type":"result","is_error":false,"num_turns":1,"result":"VERDICT: pass"}\n' ;;
  esac ;;
  TSK-002) case $role in
    test-engineer) mkdir -p tests; printf '[ "$(sh src/sub.sh 5 3)" = 2 ]\n' > tests/test_STR_002_sub.sh ;;
    implementer) printf 'echo $(($1 - $2))\n' > src/sub.sh ;;
    assessor) printf '{"type":"result","is_error":false,"num_turns":1,"result":"VERDICT: pass"}\n' ;;
  esac ;;
esac
"#;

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

/// Commits whose subject contains `needle`.
fn commits(root: &Path, needle: &str) -> usize {
    let o = Command::new("git").args(["log", "--format=%s"]).current_dir(root).output().unwrap();
    String::from_utf8_lossy(&o.stdout).lines().filter(|l| l.contains(needle)).count()
}

/// Session directories a role has opened for a task.
fn sessions(root: &Path, task: &str, role: &str) -> usize {
    std::fs::read_dir(root.join("se/.runs").join(task))
        .unwrap()
        .flatten()
        .filter(|e| e.path().is_dir() && e.file_name().to_string_lossy().ends_with(role))
        .count()
}

/// se's snapshot of the working tree: everything but `se/.runs` and `se/.results`.
fn snapshot(root: &Path) -> String {
    let idx = root.join(".git/reopen-test-index");
    let run = |args: &[&str]| {
        Command::new("git")
            .args(["-c", "core.hooksPath=/dev/null"])
            .args(args)
            .current_dir(root)
            .env("GIT_INDEX_FILE", &idx)
            .output()
            .unwrap()
    };
    run(&["add", "-A", "--", "."]);
    run(&["rm", "-r", "-q", "--cached", "--ignore-unmatch", "--", "se/.runs", "se/.results"]);
    let tree = run(&["write-tree"]);
    let _ = std::fs::remove_file(&idx);
    assert!(tree.status.success(), "git write-tree: {}", String::from_utf8_lossy(&tree.stderr));
    String::from_utf8_lossy(&tree.stdout).trim().to_owned()
}

/// Files that differ between two trees.
fn tree_diff(root: &Path, a: &str, b: &str) -> Vec<String> {
    let o = Command::new("git").args(["diff-tree", "-r", "--name-only", a, b]).current_dir(root).output().unwrap();
    assert!(o.status.success(), "git diff-tree {a} {b}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).lines().map(str::to_owned).collect()
}

fn project(_name: &str, agent: bool) -> common::TempProject {
    let root = common::TempProject::new();
    std::fs::create_dir_all(root.join("se")).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    let mut files: Vec<(&str, &str)> = vec![
        ("se/project-plan.md", SEMP),
        ("se/requirements.md", ITEMS),
        ("se/tasks.md", TASKS),
        ("se/gate", GATE),
        ("lint.conf", "strict\n"),
        (".gitignore", "se/.results/\nse/.runs/\n"),
    ];
    if agent {
        files.push(("fake-agent.sh", AGENT));
    }
    for (p, s) in files {
        std::fs::write(root.join(p), s).unwrap();
    }
    if agent {
        write(
            &root,
            "fake.toml",
            "command = [\"sh\", \"{root}/fake-agent.sh\"]\noutput = \"stream-json\"\ndenies_shell = true\n[tiers]\nmedium = [\"fake/model\"]\nstrong = [\"fake/reviewer\"]\n[env]\nSE_ACTION = \"{action_file}\"\n",
        );
    }
    sh(
        &root,
        "chmod +x se/gate && git init -q && git config user.name t && git config user.email t@t && git add -A && git commit -qm init",
    );
    root
}

/// Commits any standing work and tags the baseline the change is judged against.
fn baselined(root: &Path) {
    sh(root, "git add -A && git commit -qm work --allow-empty && git tag se/root/base");
}

/// STR-001 changes after the baseline; CHG-001, which the owner approved,
/// cites it, and `body` says what else the record names.
fn change_after_baseline(root: &Path, body: &str) {
    let p = root.join("se/requirements.md");
    let s = std::fs::read_to_string(&p).unwrap();
    let s = s
        .replace("`add 2 3` prints 5.", "`add 2 3` prints 6.")
        .replace("shall print the sum of two integers", "shall print one more than the sum of two integers");
    std::fs::write(&p, s).unwrap();
    write(
        root,
        "se/changes.md",
        &format!("# Changes\n\n## CHG-001 Sum gains one\nfrom: STR-001\napproved: yes: owner approved\n\n{body}\n"),
    );
    sh(root, "git add -A && git commit -qm change");
}

/// Both requirements change after the baseline; one approved CHG cites both.
fn change_both_after_baseline(root: &Path) {
    let p = root.join("se/requirements.md");
    let s = std::fs::read_to_string(&p).unwrap();
    let s = s
        .replace("`add 2 3` prints 5.", "`add 2 3` prints 6.")
        .replace("shall print the sum of two integers", "shall print one more than the sum of two integers")
        .replace("`sub 5 3` prints 2.", "`sub 5 3` prints 4.");
    std::fs::write(&p, s).unwrap();
    write(
        root,
        "se/changes.md",
        "# Changes\n\n## CHG-001 Both operations change\nfrom: STR-001, STR-002\napproved: yes: owner approved\n\nThe owner changed both criteria.\n",
    );
    sh(root, "git add -A && git commit -qm change");
}

/// Takes a task to done through dedicated sessions: the writer locks its
/// test, the implementer passes the verifying gate, the assessor passes review.
fn to_done(root: &Path, task: &str, test_path: &str, test: &str, code_path: &str, code: &str) {
    let a = json(root, &["step", "--task", task]);
    assert_eq!(a["role"], "test-engineer", "the writer runs first: {a}");
    write(root, test_path, test);
    let r = json(root, &["report", a["run_id"].as_str().unwrap()]);
    assert_eq!(r["ok"], true, "the writer locks its test: {r}");
    let a = json(root, &["step", "--task", task]);
    assert_eq!(a["role"], "implementer", "{a}");
    write(root, code_path, code);
    let r = json(root, &["report", a["run_id"].as_str().unwrap()]);
    assert_eq!(r["ok"], true, "the implementation passes the verifying gate: {r}");
    let a = json(root, &["step", "--task", task]);
    assert_eq!(a["role"], "assessor", "{a}");
    let f = root.join("se/.runs").join(a["run_id"].as_str().unwrap()).join("final.txt");
    std::fs::write(&f, "Looks good.\nVERDICT: pass\n").unwrap();
    let r = json(root, &["report", a["run_id"].as_str().unwrap(), "--output-file", f.to_str().unwrap()]);
    assert_eq!(r["phase"], "done", "the task is done: {r}");
}

/// The writer locks its test; the implementer fails twice, so the task is
/// blocked with a reason, escalated, and its failure counter at two.
fn blocked_at_implementer(root: &Path) {
    let a = json(root, &["step", "--task", "TSK-001"]);
    assert_eq!(a["role"], "test-engineer", "{a}");
    write(root, TPATH, TEST);
    let r = json(root, &["report", a["run_id"].as_str().unwrap()]);
    assert_eq!(r["ok"], true, "{r}");
    for i in 0..2 {
        let a = json(root, &["step", "--task", "TSK-001"]);
        assert_eq!(a["role"], "implementer", "attempt {}: {a}", i + 1);
        write(root, "src/add.sh", BAD);
        let r = json(root, &["report", a["run_id"].as_str().unwrap()]);
        assert_eq!(r["ok"], false, "attempt {} must fail: {r}", i + 1);
    }
    let st = state(root, "TSK-001");
    assert_eq!(st["phase"], "blocked", "{st}");
    assert_eq!(st["impl_failures"].as_u64(), Some(2), "{st}");
    assert_eq!(st["escalated"], true, "{st}");
    assert!(st["reason"].is_string(), "the blocked reason is recorded: {st}");
}

/// The writer locks its test; the implementer passes the verifying gate, so
/// the task waits for review.
fn at_review(root: &Path) {
    let a = json(root, &["step", "--task", "TSK-001"]);
    write(root, TPATH, TEST);
    let r = json(root, &["report", a["run_id"].as_str().unwrap()]);
    assert_eq!(r["ok"], true, "{r}");
    let a = json(root, &["step", "--task", "TSK-001"]);
    write(root, "src/add.sh", IMPL);
    let r = json(root, &["report", a["run_id"].as_str().unwrap()]);
    assert_eq!(r["ok"], true, "{r}");
    let st = state(root, "TSK-001");
    assert_eq!(st["phase"], "review", "{st}");
    assert!(st["verified"].is_string(), "the verifying gate passed: {st}");
}

#[test]
fn test_STR_049_reopened_done_task_runs_again_from_the_writer() {
    let root = project("done", false);
    to_done(&root, "TSK-001", TPATH, TEST, "src/add.sh", IMPL);
    let before = state(&root, "TSK-001");
    let n = before["log"].as_array().map(Vec::len).unwrap_or(0);
    let old = before["locked"][TPATH].as_str().unwrap().to_owned();
    assert!(before["verified"].is_string(), "the done task passed the verifying gate: {before}");
    baselined(&root);
    // The requirement changes after the baseline; the approved CHG names the
    // test, so the reopened writer may change it.
    change_after_baseline(&root, "The sum gains one; tests/test_STR_001_add.sh now expects it.");
    let (code, out) = se(&root, &["reopen"], None);
    assert_eq!(code, 0, "the owner reopens the work the change invalidates: {out}");
    assert!(out.contains("TSK-001"), "the reopened task is named: {out}");
    let tasks = read(&root, "se/tasks.md");
    assert!(tasks.contains("## TSK-001 Add\nsee: STR-001\nstatus: todo"), "the task reads todo: {tasks}");
    // The saved state stands as a new task's would.
    let st = state(&root, "TSK-001");
    assert_eq!(st["phase"], "writer", "the task restarts at the phase a new task starts in: {st}");
    assert!(st["reason"].is_null(), "no open reason is left: {st}");
    assert!(st["run"].is_null(), "no run is left behind: {st}");
    assert_eq!(st["writer_failures"].as_u64(), Some(0), "{st}");
    assert_eq!(st["impl_failures"].as_u64(), Some(0), "{st}");
    assert_eq!(st["review_failures"].as_u64(), Some(0), "the failure counters are cleared: {st}");
    assert_eq!(st["escalated"], false, "the escalation is cleared: {st}");
    assert!(st["verified"].is_null(), "the verified tree is cleared: {st}");
    assert!(st["pending"].is_null(), "no pending commit is left: {st}");
    assert_eq!(st["seq"].as_u64(), Some(3), "the session numbering is kept: {st}");
    assert_eq!(st["locked"][TPATH].as_str(), Some(old.as_str()), "the accepted test stays locked: {st}");
    // Change tracking starts from the current tree: the earlier round's work
    // is not work the reopened task still owes.
    let start = st["start_tree"].as_str().unwrap_or_default().to_owned();
    assert!(!start.is_empty(), "the task tracks its changes from a tree: {st}");
    let diff = tree_diff(&root, &start, &snapshot(&root));
    assert!(
        !diff.iter().any(|p| p == TPATH || p == "src/add.sh"),
        "no earlier work counts as changed since the reopened task started: {diff:?}"
    );
    assert!(log_tail(&st, n).to_lowercase().contains("reopen"), "the task log records the reopening: {st}");
    let prog = read(&root, "se/progress.md");
    assert!(
        prog.contains("TSK-001") && prog.to_lowercase().contains("reopen"),
        "se/progress.md records the reopening: {prog}"
    );
    // The next step spawns the reopened task's writer, not a done answer.
    let a = json(&root, &["step"]);
    assert_eq!(a["action"], "spawn", "the reopened task is work again: {a}");
    assert_eq!(a["task"], "TSK-001", "the task with saved state comes first: {a}");
    assert_eq!(a["role"], "test-engineer", "the work starts where a new task would: {a}");
    assert_eq!(a["run_id"], "TSK-001/004-test-engineer", "the session numbering continues: {a}");
    // The writer changes the test the record names, and the lock moves with it.
    write(&root, TPATH, TEST2);
    let r = json(&root, &["report", "TSK-001/004-test-engineer"]);
    assert_eq!(r["ok"], true, "the changed test is accepted under the approved CHG: {r}");
    assert_eq!(r["phase"], "implementer", "{r}");
    let now = blob(&root, TPATH);
    let st = state(&root, "TSK-001");
    assert_eq!(st["locked"][TPATH].as_str(), Some(now.as_str()), "the lock covers the changed test: {st}");
    // The implementer redoes the work; the review passes; the task is done again.
    let a = json(&root, &["step", "--task", "TSK-001"]);
    assert_eq!(a["role"], "implementer", "{a}");
    write(&root, "src/add.sh", IMPL2);
    let r = json(&root, &["report", a["run_id"].as_str().unwrap()]);
    assert_eq!(r["ok"], true, "the redone work passes the verifying gate: {r}");
    let a = json(&root, &["step", "--task", "TSK-001"]);
    assert_eq!(a["role"], "assessor", "{a}");
    let f = root.join("se/.runs").join(a["run_id"].as_str().unwrap()).join("final.txt");
    std::fs::write(&f, "Redone for the new sum.\nVERDICT: pass\n").unwrap();
    let r = json(&root, &["report", a["run_id"].as_str().unwrap(), "--output-file", f.to_str().unwrap()]);
    assert_eq!(r["phase"], "done", "the task is taken to done again: {r}");
    let tasks = read(&root, "se/tasks.md");
    assert!(tasks.contains("## TSK-001 Add\nsee: STR-001\nstatus: done"), "{tasks}");
    assert_eq!(read(&root, "se/progress.md").matches("TSK-001 done").count(), 2, "the task is done twice");
}

#[test]
fn test_STR_049_run_does_the_reopened_work_then_the_later_task() {
    let root = project("run", true);
    // The first round delivers the baselined requirement. The run is capped at
    // the task's three sessions, so it stops with the task done and its feat
    // commit still pending, as an open-ended run leaves it.
    let (code, out) = se(&root, &["run", "--harness-file", "fake.toml", "--max-sessions", "3"], None);
    assert_ne!(code, 0, "the capped run stops after the task's sessions: {out}");
    assert!(out.contains("stopped after 3 sessions"), "{out}");
    let st = state(&root, "TSK-001");
    assert_eq!(st["phase"], "done", "the first round finished the task: {st}");
    assert!(st["pending"].is_array(), "an open-ended run holds the feat commit back: {st}");
    baselined(&root);
    change_after_baseline(&root, "The sum gains one; tests/test_STR_001_add.sh now expects it.");
    let (code, out) = se(&root, &["reopen"], None);
    assert_eq!(code, 0, "{out}");
    let st = state(&root, "TSK-001");
    assert_eq!(st["phase"], "writer", "the reopened task starts at the writer again: {st}");
    assert!(st["pending"].is_null(), "the pending commit from the earlier round is cleared: {st}");
    assert_eq!(st["seq"].as_u64(), Some(3), "the session numbering is kept: {st}");
    assert_eq!(
        commits(&root, "feat(TSK-001)"),
        0,
        "the owner already committed that work, so there is nothing left to land"
    );
    // The next run redoes the reopened work and then the later todo task.
    let (code, out) = se(&root, &["run", "--harness-file", "fake.toml"], None);
    assert_eq!(code, 0, "the run finishes the reopened work and the later task: {out}");
    let i = out.find("TSK-001/004-test-engineer").expect("the reopened task's writer runs again");
    let j = out.find("TSK-002/001-test-engineer").expect("the later task runs");
    assert!(i < j, "the later task is not held up by the reopened one: {out}");
    let tasks = read(&root, "se/tasks.md");
    assert!(tasks.contains("## TSK-001 Add\nsee: STR-001\nstatus: done"), "the reopened task is done again: {tasks}");
    assert!(tasks.contains("## TSK-002 Subtract\nsee: STR-002\nstatus: done"), "the later task is done: {tasks}");
    assert_eq!(read(&root, TPATH), TEST2, "the changed test stands");
    assert_eq!(read(&root, "src/add.sh"), IMPL2, "the implementation was redone");
    assert_eq!(read(&root, "tests/test_STR_002_sub.sh"), SUB_TEST, "the later task's test stands");
    assert_eq!(read(&root, "src/sub.sh"), SUB_IMPL, "the later task's code stands");
    for role in ["test-engineer", "implementer", "assessor"] {
        assert_eq!(sessions(&root, "TSK-001", role), 2, "TSK-001 ran each {role} session twice");
        assert_eq!(sessions(&root, "TSK-002", role), 1, "TSK-002 ran each {role} session once");
    }
    assert_eq!(read(&root, "se/progress.md").matches("TSK-001 done").count(), 2, "the task is done twice");
    assert_eq!(commits(&root, "feat(TSK-001)"), 1, "the redone work is committed once");
    assert_eq!(commits(&root, "feat(TSK-002)"), 1, "the later task is committed once");
}

#[test]
fn test_STR_049_an_unnamed_test_stays_locked_after_reopen() {
    let root = project("locked", false);
    to_done(&root, "TSK-001", TPATH, TEST, "src/add.sh", IMPL);
    let before = state(&root, "TSK-001");
    let old = before["locked"][TPATH].as_str().unwrap().to_owned();
    baselined(&root);
    // The approved record cites the requirement but names no test.
    change_after_baseline(&root, "The sum gains one; the writer rewords the test.");
    let (code, out) = se(&root, &["reopen"], None);
    assert_eq!(code, 0, "{out}");
    let a = json(&root, &["step", "--task", "TSK-001"]);
    assert_eq!(a["role"], "test-engineer", "the reopened task runs a writer session: {a}");
    // The writer changes the accepted test anyway.
    write(&root, TPATH, TEST2);
    let r = json(&root, &["report", a["run_id"].as_str().unwrap()]);
    assert_ne!(r["ok"], true, "a changed test no record names is not accepted: {r}");
    assert_eq!(read(&root, TPATH), TEST, "the locked test is restored byte-identically");
    let st = state(&root, "TSK-001");
    assert_eq!(st["locked"][TPATH].as_str(), Some(old.as_str()), "the lock still covers the accepted test: {st}");
    assert_eq!(st["phase"], "writer", "the task is not advanced past the writer: {st}");
    let joined =
        r["messages"].as_array().into_iter().flatten().filter_map(|m| m.as_str()).collect::<Vec<&str>>().join("\n");
    assert!(joined.contains("restored") && joined.contains(TPATH), "the report names the restored test: {r}");
}

#[test]
fn test_STR_049_a_blocked_task_is_reopened_like_a_new_task() {
    let root = project("blocked", false);
    blocked_at_implementer(&root);
    let before = state(&root, "TSK-001");
    let n = before["log"].as_array().map(Vec::len).unwrap_or(0);
    baselined(&root);
    change_after_baseline(&root, "The sum gains one; tests/test_STR_001_add.sh now expects it.");
    let (code, out) = se(&root, &["reopen"], None);
    assert_eq!(code, 0, "a blocked task delivering the changed item is reopened: {out}");
    let tasks = read(&root, "se/tasks.md");
    assert!(tasks.contains("## TSK-001 Add\nsee: STR-001\nstatus: todo"), "the task reads todo: {tasks}");
    let st = state(&root, "TSK-001");
    assert_eq!(st["phase"], "writer", "the blocked task restarts at the writer: {st}");
    assert!(st["reason"].is_null(), "the blocked reason is cleared: {st}");
    assert!(st["run"].is_null(), "no run is left behind: {st}");
    assert_eq!(st["writer_failures"].as_u64(), Some(0), "{st}");
    assert_eq!(st["impl_failures"].as_u64(), Some(0), "the failure counters are cleared: {st}");
    assert_eq!(st["review_failures"].as_u64(), Some(0), "{st}");
    assert_eq!(st["escalated"], false, "the escalation is cleared: {st}");
    assert_eq!(st["seq"].as_u64(), Some(3), "the session numbering is kept: {st}");
    assert!(log_tail(&st, n).to_lowercase().contains("reopen"), "the task log records the reopening: {st}");
    let prog = read(&root, "se/progress.md");
    assert!(
        prog.contains("TSK-001") && prog.to_lowercase().contains("reopen"),
        "se/progress.md records the reopening: {prog}"
    );
    let a = json(&root, &["step", "--task", "TSK-001"]);
    assert_eq!(a["action"], "spawn", "the next run does the work again: {a}");
    assert_eq!(a["role"], "test-engineer", "the work starts where a new task would: {a}");
}

#[test]
fn test_STR_049_a_task_awaiting_review_is_reopened_like_a_new_task() {
    let root = project("review", false);
    at_review(&root);
    baselined(&root);
    change_after_baseline(&root, "The sum gains one; tests/test_STR_001_add.sh now expects it.");
    let (code, out) = se(&root, &["reopen"], None);
    assert_eq!(code, 0, "a task waiting for review is reopened: {out}");
    let tasks = read(&root, "se/tasks.md");
    assert!(tasks.contains("## TSK-001 Add\nsee: STR-001\nstatus: todo"), "the task reads todo: {tasks}");
    let st = state(&root, "TSK-001");
    assert_eq!(st["phase"], "writer", "the task under review restarts at the writer: {st}");
    assert!(st["verified"].is_null(), "the verified tree is cleared: {st}");
    assert!(st["reason"].is_null(), "{st}");
    let a = json(&root, &["step", "--task", "TSK-001"]);
    assert_eq!(a["action"], "spawn", "the next run does the work again: {a}");
    assert_eq!(a["role"], "test-engineer", "the work starts where a new task would: {a}");
}

/// STR-001 changes and only the requirement and its record are committed, so
/// whatever a task left uncommitted stays so.
fn change_requirement_only(root: &Path) {
    let s = read(root, "se/requirements.md").replace("`add 2 3` prints 5.", "`add 2 3` prints 6.");
    write(root, "se/requirements.md", &s);
    write(
        root,
        "se/changes.md",
        "# Changes\n\n## CHG-001 Sum gains one\nfrom: STR-001\napproved: yes: owner approved\n\nChanges tests/test_STR_001_add.sh.\n",
    );
    sh(root, "git add se/requirements.md se/changes.md && git commit -qm change");
}

#[test]
fn test_STR_049_finished_work_waiting_for_its_commit_is_committed_by_reopen() {
    let root = project("pending", true);
    sh(&root, "git tag se/root/base");
    se(&root, &["run", "--harness-file", "fake.toml", "--max-sessions", "3"], None);
    let st = state(&root, "TSK-001");
    assert!(st["phase"] == "done" && st["pending"].is_array(), "finished, its commit held back: {st}");
    change_requirement_only(&root);
    let (code, out) = se(&root, &["reopen"], None);
    assert_eq!(code, 0, "{out}");
    assert_eq!(commits(&root, "feat(TSK-001)"), 1, "the finished work is committed before the task starts over");
    let o = Command::new("git").args(["show", "HEAD:src/add.sh"]).current_dir(&*root).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&o.stdout), IMPL, "with the code that passed");
    let st = state(&root, "TSK-001");
    assert_eq!(st["phase"], "writer", "{st}");
    assert!(st["pending"].is_null(), "nothing is left to commit: {st}");
    assert!(read(&root, "se/tasks.md").contains("## TSK-001 Add\nsee: STR-001\nstatus: todo"), "and it is to do");
}

#[test]
fn test_STR_049_unfinished_work_stays_tracked_after_reopen() {
    let root = project("unfinished", false);
    sh(&root, "git tag se/root/base");
    at_review(&root);
    change_requirement_only(&root);
    let (code, out) = se(&root, &["reopen"], None);
    assert_eq!(code, 0, "{out}");
    let st = state(&root, "TSK-001");
    assert_eq!(st["phase"], "writer", "{st}");
    let diff = tree_diff(&root, st["start_tree"].as_str().unwrap_or_default(), &snapshot(&root));
    assert!(diff.iter().any(|p| p == "src/add.sh"), "uncommitted code still counts as the task's change: {diff:?}");
}

#[test]
fn test_STR_049_a_todo_task_with_a_finished_state_runs_again() {
    let root = project("todo-finished", false);
    to_done(&root, "TSK-001", TPATH, TEST, "src/add.sh", IMPL);
    // An earlier se left the task reading todo while its saved state stays
    // finished; the reopening must catch it too.
    let tasks = read(&root, "se/tasks.md");
    write(&root, "se/tasks.md", &tasks.replacen("status: done", "status: todo", 1));
    let before = state(&root, "TSK-001");
    let n = before["log"].as_array().map(Vec::len).unwrap_or(0);
    baselined(&root);
    change_after_baseline(&root, "The sum gains one; tests/test_STR_001_add.sh now expects it.");
    let (code, out) = se(&root, &["reopen"], None);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("TSK-001"), "the task is reopened although it already reads todo: {out}");
    let st = state(&root, "TSK-001");
    assert_eq!(st["phase"], "writer", "the finished saved state is rewound: {st}");
    assert!(log_tail(&st, n).to_lowercase().contains("reopen"), "the task log records the reopening: {st}");
    let a = json(&root, &["step"]);
    assert_eq!(a["action"], "spawn", "the next step runs the work again instead of answering done: {a}");
    assert_eq!(a["task"], "TSK-001", "{a}");
    assert_eq!(a["role"], "test-engineer", "the work starts where a new task would: {a}");
}

#[test]
fn test_STR_049_reopen_is_refused_while_a_session_of_an_affected_task_runs() {
    let root = project("open-session", false);
    // TSK-002 is done; TSK-001 has an open writer session. Both deliver
    // requirements that change after the baseline.
    to_done(&root, "TSK-002", "tests/test_STR_002_sub.sh", SUB_TEST, "src/sub.sh", SUB_IMPL);
    let a = json(&root, &["step", "--task", "TSK-001"]);
    assert_eq!(a["role"], "test-engineer", "the writer session of TSK-001 is open: {a}");
    baselined(&root);
    change_both_after_baseline(&root);
    let before1 = state(&root, "TSK-001");
    let before2 = state(&root, "TSK-002");
    let tasks_before = read(&root, "se/tasks.md");
    let progress_before = read(&root, "se/progress.md");
    let (code, out) = se(&root, &["reopen"], None);
    assert_ne!(code, 0, "reopen must be refused while a session of an affected task runs: {out}");
    assert!(out.contains("TSK-001"), "the refusal names the task with the open session: {out}");
    assert_eq!(state(&root, "TSK-001"), before1, "nothing is written to the task with the open session");
    assert_eq!(state(&root, "TSK-002"), before2, "nothing is written to any task before the refusal");
    assert_eq!(read(&root, "se/tasks.md"), tasks_before, "no status is flipped");
    assert_eq!(read(&root, "se/progress.md"), progress_before, "no progress line is written");
    // Inside a session the command is refused, as rewind is.
    let outside = common::TempProject::new();
    let action = outside.join("action.json");
    std::fs::write(&action, a.to_string()).unwrap();
    let (code, out) = se(&root, &["reopen"], Some(action.as_path()));
    assert_ne!(code, 0, "reopen is an owner command; it cannot run inside a session: {out}");
    assert!(out.to_lowercase().contains("session"), "the refusal says why: {out}");
    assert_eq!(state(&root, "TSK-001"), before1, "still nothing is written");
    // Once the session is reported, every affected task is reopened.
    write(&root, TPATH, TEST);
    let r = json(&root, &["report", a["run_id"].as_str().unwrap()]);
    assert_eq!(r["ok"], true, "the writer session is reported: {r}");
    // The report undid the owner's change in the working files, as it does any
    // edit under se/ made while a session is open. The owner's commit has it.
    assert!(!read(&root, "se/requirements.md").contains("prints 6."), "the report reverted the open-session edit");
    sh(&root, "git checkout -q HEAD -- se/requirements.md se/changes.md");
    let (code, out) = se(&root, &["reopen"], None);
    assert_eq!(code, 0, "the owner can reopen once no session runs: {out}");
    let tasks = read(&root, "se/tasks.md");
    assert!(tasks.contains("## TSK-001 Add\nsee: STR-001\nstatus: todo"), "each affected task reads todo: {tasks}");
    assert!(
        tasks.contains("## TSK-002 Subtract\nsee: STR-002\nstatus: todo"),
        "the done task is reopened too: {tasks}"
    );
    for task in ["TSK-001", "TSK-002"] {
        assert_eq!(state(&root, task)["phase"], "writer", "{task} restarts at the phase a new task starts in");
    }
}

#[test]
fn test_STR_049_reopen_waiting_for_a_gate_keeps_what_changed_meanwhile() {
    let root = project("waits", false);
    to_done(&root, "TSK-001", TPATH, TEST, "src/add.sh", IMPL);
    write(&root, "se/gate", &GATE.replace("fast() {", "fast() { mkdir -p target; echo up > target/started; sleep 2;"));
    write(&root, ".gitignore", "se/.results/\nse/.runs/\ntarget/\n");
    baselined(&root);
    change_after_baseline(&root, "Changes tests/test_STR_001_add.sh.");
    let bin = env!("CARGO_BIN_EXE_se");
    let spawn = |args: &[&str]| {
        Command::new(bin)
            .args(args)
            .current_dir(&*root)
            .env_remove("SE_ROOT")
            .env_remove("SE_ACTION")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap()
    };
    let mut gate = spawn(&["gate", "fast"]);
    for _ in 0..500 {
        if root.join("target/started").exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    // reopen starts, reads the project and waits for the gate's lock; then the
    // task file gains a task before the gate ends.
    let mut reopen = spawn(&["reopen"]);
    std::thread::sleep(std::time::Duration::from_millis(500));
    let waiting = reopen.try_wait().unwrap().is_none() && gate.try_wait().unwrap().is_none();
    let added =
        format!("{}\n## TSK-003 Later\nsee: STR-002\nstatus: todo\nowns: src/later.sh\n", read(&root, "se/tasks.md"));
    write(&root, "se/tasks.md", &added);
    gate.wait().unwrap();
    assert!(reopen.wait().unwrap().success(), "reopen succeeds once the gate ends");
    assert!(waiting, "reopen waited for the gate");
    let tasks = read(&root, "se/tasks.md");
    assert!(tasks.contains("TSK-003"), "what was written meanwhile is kept: {tasks}");
    assert!(tasks.contains("## TSK-001 Add\nsee: STR-001\nstatus: todo"), "and the task is reopened: {tasks}");
}
