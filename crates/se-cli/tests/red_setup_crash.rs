#![allow(non_snake_case)]
//! SYR-029 / CHG-037: the writer's red check does not count a failing test
//! whose JUnit failure text matches a setup-error pattern (STR-008, STR-007).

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
/// The gate's test mode writes the JUnit the test writer left in tests/result.xml.
const GATE: &str = r#"#!/bin/sh
case $1 in
  fast) grep -q strict lint.conf ;;
  test|full) cp tests/result.xml "$SE_RESULTS/junit.xml"; exit 1 ;;
  mutate) exit 0 ;;
esac
"#;

fn sh(root: &Path, cmd: &str) {
    assert!(Command::new("sh").arg("-c").arg(cmd).current_dir(root).status().unwrap().success(), "{cmd}");
}

fn write(root: &Path, p: &str, s: &str) {
    let f = root.join(p);
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(f, s).unwrap();
}

fn run(root: &Path, args: &[&str]) -> (bool, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_se"))
        .args(args)
        .current_dir(root)
        .env_remove("SE_ROOT")
        .env_remove("SE_ACTION")
        .env("XDG_CONFIG_HOME", root.join("no-global-config"))
        .output()
        .unwrap();
    (o.status.success(), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}

fn project(plan_extra: &str) -> common::TempProject {
    let root = common::TempProject::new();
    std::fs::create_dir_all(root.join("se")).unwrap();
    write(&root, "se/project-plan.md", &format!("{SEMP}{plan_extra}"));
    write(&root, "se/requirements.md", ITEMS);
    write(&root, "se/tasks.md", TASKS);
    write(&root, "se/gate", GATE);
    write(&root, "lint.conf", "strict\n");
    write(&root, ".gitignore", "se/.results/\nse/.runs/\ntarget/\n");
    sh(
        &root,
        "chmod +x se/gate && git init -q && git config user.name t && git config user.email t@t && git add -A && git commit -qm base",
    );
    root
}

fn junit(name: &str, msg: &str, body: &str) -> String {
    format!("<testsuite><testcase name=\"{name}\"><failure message=\"{msg}\">{body}</failure></testcase></testsuite>\n")
}

/// Runs the writer session with the given JUnit and returns the report.
fn report(root: &Path, xml: &str) -> Value {
    let (_, a) = run(root, &["step", "--task", "TSK-001", "--json"]);
    let a: Value = serde_json::from_str(&a).unwrap_or_else(|e| panic!("{e}: {a}"));
    write(root, "tests/result.xml", xml);
    let (_, r) = run(root, &["report", a["run_id"].as_str().unwrap(), "--json"]);
    serde_json::from_str(&r).unwrap_or_else(|e| panic!("{e}: {r}"))
}

#[test]
fn test_SYR_029_unwrap_on_not_found_is_rejected_naming_the_test() {
    let root = project("");
    let body = "thread panicked: called `Result::unwrap()` on an `Err` value: NotFound";
    let r = report(&root, &junit("test_STR_001_add", "panicked", body));
    let s = r.to_string();
    assert_eq!(r["ok"], false, "{s}");
    assert!(s.contains("red check"), "{s}");
    assert!(s.contains("test_STR_001_add fails in setup, not at a check"), "{s}");
    assert!(s.contains("Result::unwrap()"), "the matched line is named: {s}");
    assert!(s.contains("fix the test's setup"), "{s}");
}

#[test]
fn test_SYR_029_setup_text_in_the_message_attribute_is_rejected() {
    let root = project("");
    let r = report(&root, &junit("test_STR_001_add", "No such file or directory (os error 2)", "backtrace"));
    let s = r.to_string();
    assert_eq!(r["ok"], false, "{s}");
    assert!(s.contains("fails in setup, not at a check"), "{s}");
}

#[test]
fn test_SYR_029_assertion_failure_is_accepted() {
    let root = project("");
    let body = "assertion `left == right` failed\n  left: 0\n right: 5";
    let r = report(&root, &junit("test_STR_001_add", "assertion failed", body));
    assert_eq!(r["ok"], true, "an assertion failure still counts as red: {r}");
}

#[test]
fn test_SYR_029_plan_red_check_pattern_rejects_custom_failure_text() {
    let root = project("\n## Red check\n\n- fixture is missing: \\w+\n");
    let r = report(&root, &junit("test_STR_001_add", "boom", "fixture is missing: users.db"));
    let s = r.to_string();
    assert_eq!(r["ok"], false, "{s}");
    assert!(s.contains("fails in setup, not at a check") && s.contains("fixture is missing"), "{s}");
}

#[test]
fn test_SYR_029_custom_failure_text_without_plan_pattern_is_accepted() {
    let root = project("");
    let r = report(&root, &junit("test_STR_001_add", "boom", "fixture is missing: users.db"));
    assert_eq!(r["ok"], true, "{r}");
}

#[test]
fn test_SYR_029_invalid_plan_pattern_is_a_check_error() {
    let root = project("\n## Red check\n\n- unclosed(group\n");
    let (ok, out) = run(&root, &["check"]);
    assert!(!ok, "an invalid regex must fail se check: {out}");
    assert!(out.contains("Red check") || out.contains("red check"), "{out}");
}
