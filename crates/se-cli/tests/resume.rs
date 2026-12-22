#![allow(non_snake_case)]
//! STR-039: a run killed mid task continues from the interrupted task on the
//! next `se run` / `se step`, with no agreed work (locked tests, committed or
//! kept product files, task phase) lost or repeated.

use serde_json::Value;
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::Command;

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
fast() {
  grep -q strict lint.conf || return 1
  for f in tests/*.sh src/*.sh; do [ -e "$f" ] || continue; sh -n "$f" || return 1; done
}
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
const ADD_TEST: &str = "[ \"$(sh src/add.sh 2 3)\" = 5 ]\n";
const ADD_IMPL: &str = "echo $(($1 + $2))\n";
const SUB_IMPL: &str = "echo $(($1 - $2))\n";
const TPATH: &str = "tests/test_STR_001_add.sh";

/// The executor. The writer of TSK-001 locks its test, then the implementer
/// writes the product code and kills the `se` process running the task: a run
/// killed mid task, after test locking and during implementation. The resumed
/// implementer session writes nothing, so only work kept on disk can finish
/// the task. TSK-002 is ordinary new work the run has not reached yet.
const AGENT: &str = r#"task=$(basename "$(dirname "$(dirname "$SE_ACTION")")")
role=$(sed -n 's/.*"role":"\([a-z-]*\)".*/\1/p' "$SE_ACTION")
case $task in
  TSK-001) case $role in
    test-engineer) mkdir -p tests; printf '[ "$(sh src/add.sh 2 3)" = 5 ]\n' > tests/test_STR_001_add.sh ;;
    implementer) if [ -e se/.runs/TSK-001/.kept ]; then exit 0; fi
      printf 'echo $(($1 + $2))\n' > src/add.sh
      : > se/.runs/TSK-001/.kept
      kill -9 "$(awk '{print $4}' /proc/$$/stat 2>/dev/null || echo "${PPID:-}")"
      exit 9 ;;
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

mod common;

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
        ("fake-agent.sh", AGENT),
    ] {
        std::fs::write(root.join(p), s).unwrap();
    }
    let toml = format!(
        "command = [\"sh\", \"{}/fake-agent.sh\"]\noutput = \"stream-json\"\ndenies_shell = true\n[tiers]\nmedium = [\"fake/model\"]\nstrong = [\"fake/reviewer\"]\n[env]\nSE_ACTION = \"{{action_file}}\"\n",
        root.display()
    );
    write(&root, "fake.toml", &toml);
    sh(
        &root,
        "chmod +x se/gate && git init -q && git config user.name t && git config user.email t@t && git add -A && git commit -qm init",
    );
    root
}

/// Runs the `se` binary; a process killed by a signal reports 128+signal.
fn se(root: &Path, args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_se"))
        .args(args)
        .current_dir(root)
        .env_remove("SE_ROOT")
        .env("XDG_CONFIG_HOME", root.join("no-global-config"))
        .output()
        .unwrap();
    let code = out.status.code().unwrap_or_else(|| 128 + out.status.signal().unwrap_or(0));
    (code, format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
}

fn json(root: &Path, args: &[&str]) -> Value {
    let mut a = args.to_vec();
    a.push("--json");
    let (_, out) = se(root, &a);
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

fn git(root: &Path, args: &[&str]) -> String {
    String::from_utf8_lossy(&Command::new("git").args(args).current_dir(root).output().unwrap().stdout).into_owned()
}

fn commits(root: &Path, needle: &str) -> usize {
    git(root, &["log", "--format=%s"]).lines().filter(|l| l.contains(needle)).count()
}

fn blob(root: &Path, p: &str) -> String {
    git(root, &["hash-object", "--", p]).trim().to_owned()
}

/// Session directories a role has opened for a task.
fn sessions(root: &Path, task: &str, role: &str) -> usize {
    std::fs::read_dir(root.join("se/.runs").join(task))
        .unwrap()
        .flatten()
        .filter(|e| e.path().is_dir() && e.file_name().to_string_lossy().ends_with(role))
        .count()
}

/// A run killed mid task: the writer locked and committed its test, the
/// implementer wrote the product code, and the run died before reporting.
fn killed(name: &str) -> (common::TempProject, Value) {
    let root = project(name);
    let (code, out) = se(&root, &["run", "--task", "TSK-001", "--harness-file", "fake.toml"]);
    assert_eq!(code, 137, "the run is killed mid task: {out}");
    let st = state(&root, "TSK-001");
    assert_eq!(st["phase"], "implementer", "the task phase survived: {st}");
    assert_eq!(st["run"]["id"], "TSK-001/002-implementer", "an active run is left in progress: {st}");
    assert_eq!(read(&root, TPATH), ADD_TEST, "the locked test survived the interruption");
    assert_eq!(read(&root, "src/add.sh"), ADD_IMPL, "the kept product file survived the interruption");
    assert_eq!(commits(&root, "test(TSK-001)"), 1, "the agreed test commit is not repeated");
    (root, st)
}

#[test]
#[cfg(target_os = "linux")]
fn test_STR_039_killed_run_resumes_with_no_work_lost_or_repeated() {
    let (root, st) = killed("resume");
    // The next step continues the interrupted task at the interrupted phase.
    let a = json(&root, &["step"]);
    assert_eq!(a["action"], "spawn", "{a}");
    assert_eq!(a["task"], "TSK-001", "the interrupted task is resumed: {a}");
    assert_eq!(a["role"], "implementer", "the interrupted phase is resumed: {a}");
    assert_eq!(a["run_id"], "TSK-001/002-implementer", "the active run is resumed: {a}");
    // The next run finishes the task from the interrupted point.
    let (code, out) = se(&root, &["run", "--task", "TSK-001", "--harness-file", "fake.toml"]);
    assert_eq!(code, 0, "the task finishes cleanly: {out}");
    assert_eq!(read(&root, TPATH), ADD_TEST, "the locked test is not rewritten");
    assert_eq!(blob(&root, TPATH), st["locked"][TPATH].as_str().unwrap(), "the locked test stays byte-identical");
    assert_eq!(read(&root, "src/add.sh"), ADD_IMPL, "the kept product file is not lost");
    assert_eq!(sessions(&root, "TSK-001", "test-engineer"), 1, "the writer phase is not repeated");
    assert_eq!(sessions(&root, "TSK-001", "implementer"), 1, "the interrupted session is resumed, not restarted");
    assert_eq!(commits(&root, "test(TSK-001)"), 1, "the test commit is not repeated");
    assert_eq!(commits(&root, "feat(TSK-001)"), 1, "the task is committed exactly once");
    let tasks = read(&root, "se/tasks.md");
    assert!(tasks.contains("## TSK-001 Add\nsee: STR-001\nstatus: done"), "{tasks}");
    assert_eq!(read(&root, "se/progress.md").matches("TSK-001 done").count(), 1, "the task is recorded once");
    assert_eq!(json(&root, &["step", "--task", "TSK-001"])["action"], "done");
}

#[test]
#[cfg(target_os = "linux")]
fn test_STR_039_the_interrupted_task_runs_before_new_work() {
    let (root, st) = killed("first");
    assert!(!root.join("se/.runs/TSK-002").exists(), "the other task has not started");
    assert_eq!(json(&root, &["next"])["task"], "TSK-001", "the interrupted task is the next one");
    // A run without --task resumes the interrupted task, then does new work.
    let (code, out) = se(&root, &["run", "--harness-file", "fake.toml"]);
    assert_eq!(code, 0, "{out}");
    let log = git(&root, &["log", "--format=%s"]);
    let feat1 = log.lines().position(|l| l.contains("feat(TSK-001)")).expect("TSK-001 is finished");
    let test2 = log.lines().position(|l| l.contains("test(TSK-002)")).expect("TSK-002 has started");
    assert!(feat1 < test2, "TSK-001 finished before TSK-002 began: {log}");
    assert_eq!(blob(&root, TPATH), st["locked"][TPATH].as_str().unwrap(), "the locked test is not rewritten");
    assert_eq!(read(&root, "src/add.sh"), ADD_IMPL, "the kept product file is not lost");
    assert_eq!(read(&root, "src/sub.sh"), SUB_IMPL, "the new task is done too");
    let tasks = read(&root, "se/tasks.md");
    assert!(
        tasks.contains("status: done\nowns: src/add.sh") && tasks.contains("status: done\nowns: src/sub.sh"),
        "{tasks}"
    );
    assert_eq!(sessions(&root, "TSK-001", "test-engineer"), 1, "the writer phase is not repeated");
    assert_eq!(json(&root, &["step"])["action"], "done", "no open tasks remain");
}
