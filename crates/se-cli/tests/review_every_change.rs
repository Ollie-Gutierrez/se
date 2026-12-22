#![allow(non_snake_case)]
//! CHG-034 / SYR-026: every task that changes product code is reviewed.
//!
//! `verify_implementer` asked for an assessor only when an item was key or
//! critical, or under `## Review scope` all when a test had changed, so a task
//! whose items carried none of those marks shipped its code untested and
//! unreviewed (TSK-042). A task whose changes since its start tree include any
//! path outside the plan's test paths and `se/` is reviewed before it is done,
//! whatever its items' key, critical or existing marks. A session that touched
//! nothing but files under `se/` made no code change and still finishes without
//! a review when no other rule asks for one.

use serde_json::Value;
use std::path::Path;
use std::process::Command;

mod common;

const SEMP: &str = "# SEMP

## Test paths

- tests/**

## Toolchain files

- lint.conf
";

const TASKS: &str = "# Tasks

## TSK-001 Add
see: STR-001
status: todo
owns: src/add.sh
";

/// STR-001 with or without `existing: yes`: the marks on the item must not
/// decide whether the task's code change is reviewed.
fn items(existing: bool) -> String {
    format!(
        "# Requirements

## STR-001 Add numbers
source: brief
comply: full
rationale: r
class: functional
verify: T
{}criteria: `add 2 3` prints 5.

The calculator shall print the sum of two integers.
",
        if existing { "existing: yes\n" } else { "" }
    )
}

const TEST: &str = "[ \"$(sh src/add.sh 2 3)\" = 5 ]\n";
const IMPL: &str = "echo $(($1 + $2))\n";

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
  echo '</testsuite>'; return $trc
}
case $1 in
  fast) fast ;;
  test) tests ;;
  full) rc=0; fast || rc=1; tests || rc=1; exit $rc ;;
  mutate) exit 0 ;;
esac
"#;

fn sh(root: &Path, cmd: &str) {
    let ok = Command::new("sh").arg("-c").arg(cmd).current_dir(root).status().unwrap();
    assert!(ok.success(), "{cmd}");
}

/// A git fixture project with TSK-001 open, plus any extra files (the test an
/// `existing: yes` item already has, or the implementation it already carries).
fn project(_name: &str, items: &str, extra: &[(&str, &str)]) -> common::TempProject {
    let root = common::TempProject::new();
    let mut files: Vec<(&str, &str)> = vec![
        ("se/project-plan.md", SEMP),
        ("se/requirements.md", items),
        ("se/tasks.md", TASKS),
        ("se/gate", GATE),
        ("lint.conf", "strict\n"),
        (".gitignore", "se/.results/\nse/.runs/\n"),
    ];
    files.extend_from_slice(extra);
    for (p, s) in files {
        let f = root.join(p);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, s).unwrap();
    }
    sh(
        &root,
        "chmod +x se/gate && git init -q && git config user.name t && git config user.email t@t && git add -A && git commit -qm init",
    );
    root
}

fn se(root: &Path, args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_se"))
        .args(args)
        .current_dir(root)
        .env_remove("SE_ROOT")
        .env_remove("SE_ACTION")
        .env_remove("SE_CORPUS")
        .env("XDG_CONFIG_HOME", root.join("no-global-config"))
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)),
    )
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

fn report_with(root: &Path, run: &Value, output: &str) -> Value {
    let f = root.join("se/.runs/output.txt");
    std::fs::write(&f, output).unwrap();
    json(root, &["report", run["run_id"].as_str().unwrap(), "--output-file", f.to_str().unwrap()])
}

fn write(root: &Path, p: &str, s: &str) {
    let f = root.join(p);
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(f, s).unwrap();
}

fn read(root: &Path, p: &str) -> String {
    std::fs::read_to_string(root.join(p)).unwrap_or_default()
}

fn has(v: &Value, key: &str, needle: &str) -> bool {
    v[key].as_array().is_some_and(|a| a.iter().any(|m| m.as_str().is_some_and(|s| s.contains(needle))))
}

/// Whether an assessor session was ever spawned for TSK-001.
fn assessor_spawned(root: &Path) -> bool {
    std::fs::read_dir(root.join("se/.runs/TSK-001"))
        .map(|d| d.flatten().any(|e| e.file_name().to_string_lossy().contains("assessor")))
        .unwrap_or(false)
}

/// SYR-026: an `existing: yes` item that is neither key nor critical still
/// reaches the review phase, not done, when the implementer changed owned code.
#[test]
fn test_SYR_026_existing_item_code_change_reaches_review_not_done() {
    let root = project("existing", &items(true), &[("tests/test_STR_001_add.sh", TEST)]);
    let a = step(&root, "TSK-001");
    assert_eq!(a["role"], "implementer", "an `existing: yes` item needs no test writer: {a}");
    // The implementer changes owned code outside the plan's test paths and se/.
    write(&root, "src/add.sh", IMPL);
    let r = report(&root, &a);
    assert_eq!(r["ok"], true, "the session's own work is judged as usual: {r}");
    assert_eq!(
        r["phase"], "review",
        "the implementer changed product code, so the task is not done before an assessor reviews it: {r}"
    );
    assert!(!read(&root, "se/tasks.md").contains("status: done"), "the task is not done yet");
    let rev = step(&root, "TSK-001");
    assert_eq!(rev["role"], "assessor", "the review is a session of its own: {rev}");
    assert_eq!(rev["distinct_from"], "implementer", "the reviewer is independent of the implementer: {rev}");
}

/// SYR-026: a session that changed only files under se/ made no code change and
/// still finishes without a review; the same fixture whose implementer touches
/// owned product code does get one.
#[test]
fn test_SYR_026_se_only_change_finishes_without_review() {
    // The item's test and its implementation are already committed, so the
    // implementer's only change is the question it raises through se_ask,
    // which writes se/questions.md under se/.
    let root = project("se-only", &items(true), &[("tests/test_STR_001_add.sh", TEST), ("src/add.sh", IMPL)]);
    let a = step(&root, "TSK-001");
    assert_eq!(a["role"], "implementer", "{a}");
    let (code, out) = se(&root, &["question", "add", "--node", "engine", "Which export format?"]);
    assert_eq!(code, 0, "the session raises its question: {out}");
    let r = report(&root, &a);
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(
        r["phase"], "done",
        "a session that changed nothing outside se/ is not a code change, so no rule asks for a review: {r}"
    );
    assert!(has(&r, "messages", "kept se/questions.md"), "the question the session raised is kept: {r}");
    assert!(!assessor_spawned(&root), "no assessor session was spawned for a se/-only change");

    // Counter-check: the same fixture, an implementer that also touches owned code.
    let root = project("se-only-code", &items(true), &[("tests/test_STR_001_add.sh", TEST), ("src/add.sh", IMPL)]);
    let a = step(&root, "TSK-001");
    write(&root, "src/add.sh", &format!("{IMPL}# tweak\n"));
    let r = report(&root, &a);
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["phase"], "review", "a session that changes owned product code is reviewed: {r}");
    assert_eq!(step(&root, "TSK-001")["role"], "assessor", "the next session of the task is the review: {r}");
}

/// SYR-026: the shape TSK-042 had — no key or critical item, no existing mark,
/// no test change after the writer, no `## Review scope` — is reviewed before
/// the task is done, and the review's pass is what finishes it.
#[test]
fn test_SYR_026_plain_task_code_change_is_reviewed_before_done() {
    let root = project("plain", &items(false), &[]);
    let w = step(&root, "TSK-001");
    assert_eq!(w["role"], "test-engineer", "{w}");
    write(&root, "tests/test_STR_001_add.sh", TEST);
    assert_eq!(report(&root, &w)["phase"], "implementer", "the writer's own work is judged as usual");
    let a = step(&root, "TSK-001");
    assert_eq!(a["role"], "implementer", "{a}");
    write(&root, "src/add.sh", IMPL);
    let r = report(&root, &a);
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(
        r["phase"], "review",
        "no item is key or critical and no test changed after the writer, but the owned code did: {r}"
    );
    let rev = step(&root, "TSK-001");
    assert_eq!(rev["role"], "assessor", "{rev}");
    let r2 = report_with(&root, &rev, "Looks good.\nVERDICT: pass\n");
    assert_eq!(r2["phase"], "done", "the task is done once the independent review passes: {r2}");
    assert_eq!(r2["ok"], true, "{r2}");
    assert!(read(&root, "se/reviews/ledger.jsonl").contains("TSK-001"), "the passed review is recorded");
    assert!(read(&root, "se/tasks.md").contains("status: done"), "the task is closed");
}

/// Assessor sessions spawned for TSK-001 so far.
fn assessor_runs(root: &Path) -> usize {
    std::fs::read_dir(root.join("se/.runs/TSK-001"))
        .map(|d| d.flatten().filter(|e| e.file_name().to_string_lossy().ends_with("-assessor")).count())
        .unwrap_or(0)
}

/// SYR-026: a passed review stands for the code it covered. A task put back to
/// the implementer whose tree is unchanged goes straight to done, saying the
/// review was skipped; once the code changes, it is reviewed again.
#[test]
fn test_SYR_026_passed_review_covers_unchanged_code_only() {
    let root = project("skip", &items(true), &[("tests/test_STR_001_add.sh", TEST)]);
    let a = step(&root, "TSK-001");
    write(&root, "src/add.sh", IMPL);
    assert_eq!(report(&root, &a)["phase"], "review", "the code change is reviewed the first time");
    let rev = step(&root, "TSK-001");
    let r = report_with(&root, &rev, "Looks good.\nVERDICT: pass\n");
    assert_eq!(r["phase"], "done", "{r}");
    assert!(read(&root, "se/reviews/ledger.jsonl").contains("\"verdict\":\"pass\""), "the pass is on the ledger");
    assert_eq!(assessor_runs(&root), 1);

    // The owner puts the task back; the implementer session changes nothing.
    let (code, out) = se(&root, &["rewind", "TSK-001", "--to", "implementer"]);
    assert_eq!(code, 0, "{out}");
    let a = step(&root, "TSK-001");
    assert_eq!(a["role"], "implementer", "{a}");
    let r = report(&root, &a);
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["phase"], "done", "the reviewed code is unchanged, so no second review is asked for: {r}");
    assert!(has(&r, "messages", "review skipped"), "the report says the review was skipped: {r}");
    assert_eq!(assessor_runs(&root), 1, "no second assessor session was spawned");

    // Put back again, the implementer changes the code: the pass no longer covers it.
    let (code, out) = se(&root, &["rewind", "TSK-001", "--to", "implementer"]);
    assert_eq!(code, 0, "{out}");
    let a = step(&root, "TSK-001");
    assert_eq!(a["role"], "implementer", "{a}");
    write(&root, "src/add.sh", &format!("{IMPL}# tweak\n"));
    let r = report(&root, &a);
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["phase"], "review", "changed code is reviewed again: {r}");
    assert!(!has(&r, "messages", "review skipped"), "{r}");
    assert_eq!(step(&root, "TSK-001")["role"], "assessor", "the next session is the second review");
}
