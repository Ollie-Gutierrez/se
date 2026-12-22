#![allow(non_snake_case)]
//! SYR-027 / CHG-034: a task naming `red-base: <commit>` checks its tests
//! against the code before it shipped, so tests written after their code are
//! still judged (STR-008, STR-007). The red check runs on a clean copy of the
//! current tree with the task's owned product files taken from that commit:
//! the tests must fail there and pass on the current tree, or the writer
//! report fails naming the item; a red-base that is not an ancestor of HEAD
//! is an error.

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
/// Two items: STR-001's code already worked before it shipped, STR-002's did
/// not, so a red-base report blames the first item and not the second.
const ITEMS2: &str = "# Requirements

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
criteria: `sub 5 2` prints 3.

The calculator shall print the difference of two integers.
";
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
const ADD_TEST: &str = "[ \"$(sh src/add.sh 2 3)\" = 5 ]\n";
const SUB_TEST: &str = "[ \"$(sh src/sub.sh 5 2)\" = 3 ]\n";
const TPATH: &str = "tests/test_STR_001_add.sh";
const TPATH2: &str = "tests/test_STR_002_sub.sh";
/// The product code before it shipped: wrong.
const BAD: &str = "echo 0\n";
/// The product code after it shipped: correct.
const GOOD: &str = "echo $(($1 + $2))\n";
/// Behaviour-identical to [`GOOD`]: the add code already worked at the base.
const GOOD_OLDER: &str = "echo $(($1+$2))\n";
const SUB: &str = "echo $(($1 - $2))\n";

fn sh(root: &Path, cmd: &str) {
    assert!(Command::new("sh").arg("-c").arg(cmd).current_dir(root).status().unwrap().success(), "{cmd}");
}

fn out(root: &Path, cmd: &str) -> String {
    let o = Command::new("sh").arg("-c").arg(cmd).current_dir(root).output().unwrap();
    String::from_utf8_lossy(&o.stdout).trim().to_owned()
}

/// Runs the `se` binary with `--json`, parsing whatever JSON it prints, error
/// objects included.
fn json(root: &Path, args: &[&str]) -> Value {
    let mut a = args.to_vec();
    a.push("--json");
    let o = Command::new(env!("CARGO_BIN_EXE_se"))
        .args(&a)
        .current_dir(root)
        .env_remove("SE_ROOT")
        .env_remove("SE_ACTION")
        .env("XDG_CONFIG_HOME", root.join("no-global-config"))
        .output()
        .unwrap();
    let s = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    serde_json::from_str(&s).unwrap_or_else(|e| panic!("{e}: {s}"))
}

fn write(root: &Path, p: &str, s: &str) {
    let f = root.join(p);
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(f, s).unwrap();
}

/// The persisted task state, `se/.runs/<TSK>/state.json`.
fn state(root: &Path, task: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(root.join(format!("se/.runs/{task}/state.json"))).unwrap()).unwrap()
}

fn blob(root: &Path, p: &str) -> String {
    out(root, &format!("git hash-object -- {p}"))
}

fn tasks(sees: &str, owns: &str, red_base: &str) -> String {
    format!("# Tasks\n\n## TSK-001 Add\nsee: {sees}\nstatus: todo\nowns: {owns}\nred-base: {red_base}\n")
}

/// A git fixture: the skeleton and `base_files` are committed (that commit is
/// the red base), the product code ships in the next commit, and the task,
/// written last, names the red base. Returns the base commit.
fn shipped(
    items: &str,
    sees: &str,
    owns: &str,
    base_files: &[(&str, &str)],
    ship_files: &[(&str, &str)],
) -> (common::TempProject, String) {
    let root = common::TempProject::new();
    std::fs::create_dir_all(root.join("se")).unwrap();
    let mut files: Vec<(&str, &str)> = vec![
        ("se/project-plan.md", SEMP),
        ("se/requirements.md", items),
        ("se/gate", GATE),
        ("lint.conf", "strict\n"),
        (".gitignore", "se/.results/\nse/.runs/\ntarget/\n"),
    ];
    files.extend_from_slice(base_files);
    for (p, s) in &files {
        write(&root, p, s);
    }
    sh(
        &root,
        "chmod +x se/gate && git init -q && git config user.name t && git config user.email t@t && git add -A && git commit -qm base",
    );
    let base = out(&root, "git rev-parse HEAD");
    for (p, s) in ship_files {
        write(&root, p, s);
    }
    sh(&root, "git add -A && git commit -qm ship");
    write(&root, "se/tasks.md", &tasks(sees, owns, &base));
    sh(&root, "git add -A && git commit -qm task");
    (root, base)
}

/// Starts the writer session, writes the tests and reports them.
fn writer_report(root: &Path, tests: &[(&str, &str)]) -> Value {
    let a = json(root, &["step", "--task", "TSK-001"]);
    assert_eq!(a["role"], "test-engineer", "{a}");
    for (p, s) in tests {
        write(root, p, s);
    }
    json(root, &["report", a["run_id"].as_str().unwrap()])
}

#[test]
fn test_SYR_027_red_base_tests_failing_at_the_base_and_passing_now_are_accepted() {
    // The code shipped in its own commit; the base still had the wrong code.
    let (root, _base) = shipped(ITEMS, "STR-001", "src/add.sh", &[("src/add.sh", BAD)], &[("src/add.sh", GOOD)]);
    let r = writer_report(&root, &[(TPATH, ADD_TEST)]);
    assert_eq!(r["ok"], true, "tests that fail at the red base and pass now must be accepted: {r}");
    assert_eq!(r["phase"], "implementer", "the task moves past the writer: {r}");
    let st = state(&root, "TSK-001");
    let h = blob(&root, TPATH);
    assert_eq!(st["locked"][TPATH].as_str(), Some(h.as_str()), "the accepted test is locked at its content: {st}");
    assert!(out(&root, "git log --all --format= --name-only").contains(TPATH), "the accepted test is committed: {r}");
    let a = json(&root, &["step", "--task", "TSK-001"]);
    assert_eq!(a["role"], "implementer", "the task has left the writer phase: {a}");
}

#[test]
fn test_SYR_027_red_base_test_passing_on_both_trees_is_rejected_naming_the_item() {
    // STR-001's code already worked at the base; STR-002's code shipped later,
    // so only STR-001's tests pass on both trees.
    let (root, _base) = shipped(
        ITEMS2,
        "STR-001, STR-002",
        "src/add.sh, src/sub.sh",
        &[("src/add.sh", GOOD_OLDER)],
        &[("src/add.sh", GOOD), ("src/sub.sh", SUB)],
    );
    let head = out(&root, "git rev-parse HEAD");
    let r = writer_report(&root, &[(TPATH, ADD_TEST), (TPATH2, SUB_TEST)]);
    assert_ne!(r["ok"], true, "a test that passes on both trees must be rejected: {r}");
    let text = r.to_string();
    assert!(text.contains("STR-001"), "the rejection must name the item whose tests pass on both trees: {r}");
    assert!(!text.contains("STR-002"), "an item whose tests fail at the base and pass now is not at fault: {r}");
    assert_ne!(r["phase"], "implementer", "the task stays with the writer: {r}");
    let st = state(&root, "TSK-001");
    assert!(st["locked"].as_object().is_some_and(|m| m.is_empty()), "no test is locked: {st}");
    assert_eq!(out(&root, "git rev-parse HEAD"), head, "nothing is committed");
}

#[test]
fn test_SYR_027_red_base_test_failing_on_the_current_tree_is_rejected_naming_the_item() {
    // The code was never right: absent at the base, wrong now, so the tests
    // fail on both trees and cannot be accepted.
    let (root, _base) = shipped(ITEMS, "STR-001", "src/add.sh", &[], &[("src/add.sh", BAD)]);
    let r = writer_report(&root, &[(TPATH, ADD_TEST)]);
    assert_ne!(r["ok"], true, "a test that fails on the current tree must be rejected: {r}");
    assert!(r.to_string().contains("STR-001"), "the rejection must name the item: {r}");
    let st = state(&root, "TSK-001");
    assert!(st["locked"].as_object().is_none_or(|m| m.is_empty()), "no test is locked: {st}");
    assert!(!out(&root, "git log --all --format= --name-only").contains(TPATH), "the test is not committed");
}

#[test]
fn test_SYR_027_red_base_not_an_ancestor_of_head_is_refused() {
    let (root, base) = shipped(ITEMS, "STR-001", "src/add.sh", &[("src/add.sh", BAD)], &[("src/add.sh", GOOD)]);
    // A commit on a side line: the base tree again, parented on the base.
    let side = out(&root, &format!("git commit-tree \"{base}^{{tree}}\" -p {base} -m side"));
    let ancestor = Command::new("sh")
        .arg("-c")
        .arg(format!("git merge-base --is-ancestor {side} HEAD"))
        .current_dir(&root)
        .status()
        .unwrap()
        .success();
    assert!(!ancestor, "fixture: the side commit must not be an ancestor of HEAD");
    let t = std::fs::read_to_string(root.join("se/tasks.md")).unwrap();
    write(&root, "se/tasks.md", &t.replace(&base, &side));
    sh(&root, "git add -A && git commit -qm side-base");
    let a = json(&root, &["step", "--task", "TSK-001"]);
    if let Some(e) = a["error"].as_str() {
        assert!(e.contains("ancestor"), "a red-base off HEAD's history is refused: {e}");
        return;
    }
    write(&root, TPATH, ADD_TEST);
    let r = json(&root, &["report", a["run_id"].as_str().unwrap()]);
    assert!(r.to_string().contains("ancestor"), "a red-base that is not an ancestor of HEAD is an error: {r}");
    assert_ne!(r["ok"], true, "{r}");
    assert_ne!(r["phase"], "implementer", "the task must not advance: {r}");
}

/// Product code that hands over to the wrong `src/legacy.sh` while that exists.
const DISPATCH: &str = "if [ -e src/legacy.sh ]; then sh src/legacy.sh \"$@\"; else echo $(($1 + $2)); fi\n";

#[test]
fn test_SYR_027_owned_file_deleted_or_renamed_since_the_base_is_restored_in_the_red_tree() {
    // src/add.sh never changed; the code was wrong at the base only because
    // src/legacy.sh was there, so the tests fail at the base only when the
    // red tree has that file again.
    for gone in ["git rm -q src/legacy.sh", "git mv src/legacy.sh src/retired.sh"] {
        let (root, _base) = shipped(
            ITEMS,
            "STR-001",
            "src/add.sh, src/legacy.sh",
            &[("src/add.sh", DISPATCH), ("src/legacy.sh", BAD)],
            &[("README.md", "shipped\n")],
        );
        sh(&root, &format!("{gone} && git commit -qm gone"));
        assert!(!root.join("src/legacy.sh").exists(), "fixture: the owned file is gone from HEAD ({gone})");
        let r = writer_report(&root, &[(TPATH, ADD_TEST)]);
        assert_eq!(r["ok"], true, "{gone}: the red tree has the file back, so the tests fail there: {r}");
        assert_eq!(r["phase"], "implementer", "{r}");
        assert!(!root.join("src/legacy.sh").exists(), "{gone}: the project itself is not rolled back");
    }
}

#[test]
fn test_SYR_027_unowned_product_file_is_not_rolled_back_in_the_red_tree() {
    // Only src/lib.sh was wrong at the base, and the task does not own it. The
    // red tree keeps its current content, so the tests pass there and are
    // refused; rolled back, they would fail there and be accepted.
    let (root, base) = shipped(
        ITEMS,
        "STR-001",
        "src/add.sh",
        &[("src/add.sh", "sh src/lib.sh \"$@\"\n"), ("src/lib.sh", BAD)],
        &[("src/lib.sh", GOOD)],
    );
    let r = writer_report(&root, &[(TPATH, ADD_TEST)]);
    assert_eq!(r["ok"], false, "the change was in a file the task does not own: {r}");
    let failures = r["failures"].as_array().unwrap();
    assert_eq!(failures.len(), 1, "the red check is the only failure: {r}");
    assert!(
        failures[0].as_str().unwrap().contains(&format!("the tests for STR-001 do not fail at red-base {base}")),
        "the tests pass on the red tree: {r}"
    );
}

#[test]
fn test_SYR_027_poisoned_build_output_does_not_influence_the_red_base_gate() {
    // The test passes wherever target/pass exists. The project's own build
    // output has it; the clean copy the red-base gate runs on must not.
    let (root, _base) = shipped(ITEMS, "STR-001", "src/add.sh", &[("src/add.sh", BAD)], &[("src/add.sh", GOOD)]);
    write(&root, "target/pass", "poison\n");
    let r = writer_report(&root, &[(TPATH, &format!("[ -e target/pass ] || {ADD_TEST}"))]);
    assert!(root.join("target/pass").is_file(), "fixture: the marker stood while the report ran");
    assert_eq!(r["ok"], true, "the marker must not make the tests pass at the red base: {r}");
    assert_eq!(r["phase"], "implementer", "{r}");
}
