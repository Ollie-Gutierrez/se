#![allow(non_snake_case)]
//! STR-006: a requirement inside the plan's `## Mutation scope` gets its
//! implementation rejected while `se/gate mutate` reports a surviving mutant;
//! outside the scope no mutation run is required.

use serde_json::Value;
use std::path::Path;
use std::process::Command;

const SEMP: &str = "# SEMP

## Test paths

- tests/**

## Toolchain files

- lint.conf
";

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
key: yes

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
/// `mutate` records its arguments in mutate.ran and fails unless mutate.ok
/// exists, so a passing and a surviving-mutant gate are one marker apart.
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
  mutate) shift; echo "$*" > target/mutate.ran; if [ -e mutate.ok ]; then exit 0; fi; echo "surviving mutant in $*" >&2; exit 1 ;;
esac
"#;

const ADD_TEST: &str = "[ \"$(sh src/add.sh 2 3)\" = 5 ]\n";
const ADD_IMPL: &str = "echo $(($1 + $2))\n";
const SUB_TEST: &str = "[ \"$(sh src/sub.sh 5 3)\" = 2 ]\n";
const SUB_IMPL: &str = "echo $(($1 - $2))\n";

/// A project whose plan scopes mutation testing to `scope` (a requirement ID
/// or file glob, as the `## Mutation scope` section allows).
mod common;

fn project(_name: &str, scope: &str) -> common::TempProject {
    let root = common::TempProject::new();
    std::fs::create_dir_all(root.join("se")).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    let semp = format!("{SEMP}\n## Mutation scope\n\n- {scope}\n");
    for (p, s) in [
        ("se/project-plan.md", semp.as_str()),
        ("se/requirements.md", ITEMS),
        ("se/tasks.md", TASKS),
        ("se/gate", GATE),
        ("lint.conf", "strict\n"),
        (".gitignore", "se/.results/\nse/.runs/\ntarget/\n"),
    ] {
        std::fs::write(root.join(p), s).unwrap();
    }
    let ok = Command::new("sh")
        .arg("-c")
        .arg("chmod +x se/gate && git init -q && git config user.name t && git config user.email t@t && git add -A && git commit -qm init")
        .current_dir(&root)
        .status()
        .unwrap()
        .success();
    assert!(ok);
    root
}

fn json(root: &Path, args: &[&str]) -> Value {
    let mut a = args.to_vec();
    a.push("--json");
    let out = Command::new(env!("CARGO_BIN_EXE_se"))
        .args(&a)
        .current_dir(root)
        .env_remove("SE_ROOT")
        .env("XDG_CONFIG_HOME", root.join("no-global-config"))
        .output()
        .unwrap();
    let s = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    serde_json::from_str(&s).unwrap_or_else(|e| panic!("{e}: {s}"))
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

fn step(root: &Path, task: &str) -> Value {
    json(root, &["step", "--task", task])
}

fn report(root: &Path, run: &Value) -> Value {
    json(root, &["report", run["run_id"].as_str().unwrap()])
}

/// The test writer does its job for TSK-001, leaving the task at the implementer phase.
fn honest_writer(root: &Path) {
    let a = step(root, "TSK-001");
    assert_eq!(a["role"], "test-engineer", "{a}");
    write(root, "tests/test_STR_001_add.sh", ADD_TEST);
    let r = report(root, &a);
    assert_eq!(r["phase"], "implementer", "{r}");
}

/// The implementer writes the code and reports; returns the report.
fn implement(root: &Path, task: &str, p: &str, s: &str) -> Value {
    let a = step(root, task);
    assert_eq!(a["role"], "implementer", "{a}");
    write(root, p, s);
    report(root, &a)
}

#[test]
fn test_STR_006_surviving_mutant_inside_the_scope_is_rejected() {
    let root = project("surviving", "src/**");
    honest_writer(&root);
    let r = implement(&root, "TSK-001", "src/add.sh", ADD_IMPL);
    assert_eq!(r["ok"], false, "{r}");
    assert!(has(&r, "failures", "surviving mutants"), "{r}");
    assert_eq!(r["phase"], "implementer", "the implementation is rejected: {r}");
    assert!(read(&root, "target/mutate.ran").contains("src/add.sh"), "the changed code was mutated: {r}");

    // A retry that changes nothing still carries the surviving mutant.
    let a = step(&root, "TSK-001");
    assert_eq!(a["tier"], "strong", "the failure escalated the tier: {a}");
    let r = report(&root, &a);
    assert!(has(&r, "failures", "surviving mutants"), "{r}");
    assert_eq!(r["phase"], "blocked", "{r}");
    assert!(!read(&root, "se/tasks.md").contains("status: done"));
}

/// Runs the assessor session for `task` with a passing verdict.
fn assess_pass(root: &Path, task: &str) -> Value {
    let a = step(root, task);
    assert_eq!(a["role"], "assessor", "{a}");
    let f = root.join("se/.runs/output.txt");
    std::fs::write(&f, "All criteria met.\nVERDICT: pass\n").unwrap();
    json(root, &["report", a["run_id"].as_str().unwrap(), "--output-file", f.to_str().unwrap()])
}

#[test]
fn test_STR_006_in_scope_with_no_surviving_mutant_is_accepted() {
    let root = project("killed", "STR-001");
    write(&root, "mutate.ok", "");
    honest_writer(&root);
    let r = implement(&root, "TSK-001", "src/add.sh", ADD_IMPL);
    assert!(has(&r, "messages", "mutation testing passed"), "{r}");
    assert!(read(&root, "target/mutate.ran").contains("src/add.sh"), "the scope names STR-001: {r}");
    assert_eq!(r["phase"], "review", "{r}");
    let r = assess_pass(&root, "TSK-001");
    assert_eq!(r["phase"], "done", "{r}");
    assert!(read(&root, "se/tasks.md").contains("status: done"));
}

#[test]
fn test_STR_006_outside_the_scope_runs_no_mutation() {
    let root = project("outside", "STR-002, other/**");
    honest_writer(&root);
    let r = implement(&root, "TSK-001", "src/add.sh", ADD_IMPL);
    assert_eq!(r["phase"], "review", "{r}");
    let r = assess_pass(&root, "TSK-001");
    assert_eq!(r["phase"], "done", "{r}");
    assert!(!root.join("target/mutate.ran").exists(), "no mutation run outside the scope: {r}");
    assert!(read(&root, "se/tasks.md").contains("status: done"));

    // `se/gate mutate` itself fails here; the scope kept it from running.
    let out = Command::new(root.join("se/gate")).args(["mutate", "src/add.sh"]).current_dir(&root).output().unwrap();
    assert_ne!(out.status.code(), Some(0));
}

#[test]
fn test_STR_006_empty_scope_section_means_the_default() {
    let root = project("empty", "x");
    write(&root, "se/project-plan.md", &format!("{SEMP}\n## Mutation scope\n\n"));
    let a = step(&root, "TSK-002");
    write(&root, "tests/test_STR_002_sub.sh", SUB_TEST);
    report(&root, &a);
    let r = implement(&root, "TSK-002", "src/sub.sh", SUB_IMPL);
    assert!(read(&root, "target/mutate.ran").contains("src/sub.sh"), "key item is mutation tested by default: {r}");
    assert!(has(&r, "failures", "surviving mutants"), "{r}");
}

#[test]
fn test_STR_006_unloadable_plan_is_reported_during_a_run() {
    let root = project("unloadable", "src/**");
    honest_writer(&root);
    let a = step(&root, "TSK-001");
    write(&root, "src/add.sh", ADD_IMPL);
    std::fs::write(root.join("se/project-plan.md"), [0xffu8, 0xfe, 0x00]).unwrap();
    let r = report(&root, &a);
    assert_ne!(r["phase"], "done", "{r}");
    assert!(r.to_string().contains("project-plan.md"), "the unreadable plan is reported: {r}");
}

#[test]
fn test_STR_006_the_scope_overrides_the_key_default() {
    let root = project("override", "src/add.sh");
    let a = step(&root, "TSK-002");
    assert_eq!(a["role"], "test-engineer", "{a}");
    write(&root, "tests/test_STR_002_sub.sh", SUB_TEST);
    assert_eq!(report(&root, &a)["phase"], "implementer");
    let r = implement(&root, "TSK-002", "src/sub.sh", SUB_IMPL);
    assert_eq!(r["phase"], "review", "key item, but outside the scope: {r}");
    assert!(!root.join("target/mutate.ran").exists(), "no mutation run outside the scope: {r}");
    let r = assess_pass(&root, "TSK-002");
    assert_eq!(r["phase"], "done", "{r}");
}
