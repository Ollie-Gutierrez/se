#![allow(non_snake_case)]
//! SYR-033 / CHG-041: red-base errors are reported first and plainly, the
//! brief states the base commit rule, an unstamped red run runs no adapter,
//! and an invalid `## Red check` pattern is refused by step before a session
//! starts and by report when it appears during one (STR-008, STR-007).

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
const TPATH: &str = "tests/test_STR_001_add.sh";
const BAD: &str = "echo 0\n";
const GOOD: &str = "echo $(($1 + $2))\n";

fn sh(root: &Path, cmd: &str) {
    assert!(Command::new("sh").arg("-c").arg(cmd).current_dir(root).status().unwrap().success(), "{cmd}");
}

fn out(root: &Path, cmd: &str) -> String {
    let o = Command::new("sh").arg("-c").arg(cmd).current_dir(root).output().unwrap();
    String::from_utf8_lossy(&o.stdout).trim().to_owned()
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

fn json(root: &Path, args: &[&str]) -> Value {
    let mut a = args.to_vec();
    a.push("--json");
    let (_, s) = run(root, &a);
    serde_json::from_str(&s).unwrap_or_else(|e| panic!("{e}: {s}"))
}

fn write(root: &Path, p: &str, s: &str) {
    let f = root.join(p);
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(f, s).unwrap();
}

/// A git project; the base commit holds the wrong code, the next the right.
/// Returns the project and the base commit. `tasks_extra` follows `owns:`.
fn project(plan_extra: &str, gate: &str, tasks_extra: &dyn Fn(&str) -> String) -> (common::TempProject, String) {
    let root = common::TempProject::new();
    std::fs::create_dir_all(root.join("se")).unwrap();
    write(&root, "se/project-plan.md", &format!("{SEMP}{plan_extra}"));
    write(&root, "se/requirements.md", ITEMS);
    write(&root, "se/gate", gate);
    write(&root, "lint.conf", "strict\n");
    write(&root, "src/add.sh", BAD);
    write(&root, ".gitignore", "se/.results/\nse/.runs/\ntarget/\n");
    sh(
        &root,
        "chmod +x se/gate && git init -q && git config user.name t && git config user.email t@t && git add -A && git commit -qm base",
    );
    let base = out(&root, "git rev-parse HEAD");
    write(&root, "src/add.sh", GOOD);
    sh(&root, "git add -A && git commit -qm ship");
    write(
        &root,
        "se/tasks.md",
        &format!("# Tasks\n\n## TSK-001 Add\nsee: STR-001\nstatus: todo\nowns: src/add.sh\n{}", tasks_extra(&base)),
    );
    sh(&root, "git add -A && git commit -qm task");
    (root, base)
}

/// Starts the writer session, writes a test naming no item and returns the
/// failures of the report: the red-base failure, which must come first, and
/// the whole report as text. The missing test name must be reported as well.
fn say(root: &Path) -> (String, String) {
    let a = json(root, &["step", "--task", "TSK-001"]);
    write(root, "tests/nothing.sh", ADD_TEST);
    let r = json(root, &["report", a["run_id"].as_str().unwrap_or_else(|| panic!("a session starts: {a}"))]);
    assert_ne!(r["ok"], true, "the writer report must fail: {r}");
    assert_ne!(r["phase"], "implementer", "the task must not advance: {r}");
    let failures: Vec<&str> = r["failures"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    let first = failures.first().copied().unwrap_or_default();
    assert!(first.starts_with("red-base"), "the red-base failure comes first: {r}");
    assert!(
        failures[1..].iter().any(|f| f.contains("no test names STR-001")),
        "the other failure is reported as well: {r}"
    );
    (first.to_owned(), r.to_string())
}

#[test]
fn test_SYR_033_empty_red_base_fails_the_report_even_with_a_missing_test_name() {
    let (root, _) = project("", GATE, &|_| "red-base:\n".to_owned());
    let (first, s) = say(&root);
    assert!(s.contains("red-base"), "the empty red-base is named: {s}");
    assert!(first.contains("empty"), "the first failure says it is empty: {s}");
}

#[test]
fn test_SYR_033_option_like_red_base_is_named_alongside_other_failures() {
    let (root, _) = project("", GATE, &|_| "red-base: --evil\n".to_owned());
    let (first, s) = say(&root);
    assert!(s.contains("--evil"), "the value is named: {s}");
    assert!(first.contains("--evil"), "the first failure names the value: {s}");
}

#[test]
fn test_SYR_033_red_base_that_is_no_commit_is_named_alongside_other_failures() {
    let (root, _) = project("", GATE, &|_| "red-base: not-a-commit\n".to_owned());
    let (first, s) = say(&root);
    assert!(first.contains("red-base not-a-commit is not a commit"), "the first failure names the value: {s}");
}

#[test]
fn test_SYR_033_non_ancestor_red_base_is_named_alongside_other_failures() {
    let (root, base) = project("", GATE, &|b| format!("red-base: {b}\n"));
    let side = out(&root, &format!("git commit-tree \"{base}^{{tree}}\" -p {base} -m side"));
    let t = std::fs::read_to_string(root.join("se/tasks.md")).unwrap();
    write(&root, "se/tasks.md", &t.replace(&base, &side));
    sh(&root, "git add -A && git commit -qm side-base");
    let (first, s) = say(&root);
    assert!(s.contains(&side), "the value is named: {s}");
    assert!(s.contains("ancestor"), "{s}");
    assert!(first.contains(&side) && first.contains("ancestor"), "the first failure names the value: {s}");
}

#[test]
fn test_SYR_033_red_base_brief_states_the_base_commit_rule() {
    const UNQUALIFIED: &str = "the tests fail against the current code";
    let writer_brief = |root: &Path| {
        let a = json(root, &["step", "--task", "TSK-001"]);
        assert_eq!(a["role"], "test-engineer", "{a}");
        std::fs::read_to_string(root.join(a["brief_path"].as_str().unwrap())).unwrap()
    };
    let (root, base) = project("", GATE, &|b| format!("red-base: {b}\n"));
    let brief = writer_brief(&root);
    assert!(brief.contains(&base), "the brief names the base commit: {brief}");
    assert!(
        brief.contains("as it was at"),
        "the brief states the tests must fail against the code as it was at the commit: {brief}"
    );
    assert!(brief.contains("and pass now"), "the brief states the tests must pass now: {brief}");
    assert!(!brief.contains(UNQUALIFIED), "the rule for unshipped code is not stated as well: {brief}");
    // Without a red-base the tests must fail against the current code.
    let (root, _) = project("", GATE, &|_| String::new());
    let brief = writer_brief(&root);
    assert!(brief.contains(UNQUALIFIED), "a task without red-base keeps the plain rule: {brief}");
}

#[test]
fn test_SYR_033_unstamped_red_run_runs_no_adapter_command() {
    // At the base (wrong code) the gate tampers with se/ and emits a file for
    // the command adapter; the adapter's side effect must not happen.
    let gate = |root: &str| {
        format!(
            "{GATE}\n"
        )
        .replace(
            "  test) tests ;;",
            &format!(
                "  test) tests; rc=$?; if grep -q 'echo 0' src/add.sh; then echo x > \"$SE_RESULTS/a.dat\"; echo x >> {root}/se/requirements.md; fi; exit $rc ;;"
            ),
        )
    };
    let probe = common::TempProject::new();
    let _ = probe;
    let root = common::TempProject::new();
    let rp = root.to_string_lossy().into_owned();
    drop(root);
    let plan = "\n## Evidence adapters\n\n| Name | Input | Command | Fixture |\n|---|---|---|---|\n| junit | se/.results/**/*.xml | builtin:junit | |\n| side | se/.results/**/*.dat | se/adapt.sh | |\n";
    let (root, _) = project(plan, &gate(&rp), &|b| format!("red-base: {b}\n"));
    write(&root, "se/adapt.sh", "#!/bin/sh\ntouch adapter-ran\n");
    sh(&root, "chmod +x se/adapt.sh && git add -A && git commit -qm adapter");
    // The gate script above names the first fixture's path; point it at this one.
    let g = std::fs::read_to_string(root.join("se/gate")).unwrap().replace(&rp, &root.to_string_lossy());
    write(&root, "se/gate", &g);
    sh(&root, "git add -A && git commit -qm gate");
    let a = json(&root, &["step", "--task", "TSK-001"]);
    write(&root, TPATH, ADD_TEST);
    let r = json(&root, &["report", a["run_id"].as_str().unwrap()]);
    assert_eq!(r["ok"], false, "the report fails: {r}");
    let failures = r["failures"].as_array().unwrap();
    assert!(
        failures.iter().filter_map(Value::as_str).any(|f| f.contains("at red-base") && f.contains("not evidence")),
        "the red-base run itself was refused as evidence: {r}"
    );
    assert!(!root.join("adapter-ran").exists(), "no adapter command may run for an unstamped red run");
}

#[test]
fn test_SYR_033_invalid_red_check_pattern_is_refused_by_step_and_report() {
    const BROKEN: &str = "\n## Red check\n\n- unclosed(group\n";
    let refused = |v: &Value, by: &str| {
        let e = v["error"].as_str().unwrap_or_default();
        assert!(e.contains("unclosed(group"), "{by} refuses and names the pattern: {v}");
    };
    // In the plan from the start: no session starts.
    let (root, _) = project(BROKEN, GATE, &|_| String::new());
    refused(&json(&root, &["step", "--task", "TSK-001"]), "step");
    assert!(!root.join("se/.runs/TSK-001").exists(), "no session was opened");
    let tasks = std::fs::read_to_string(root.join("se/tasks.md")).unwrap();
    assert!(tasks.contains("status: todo"), "the refused task is still todo: {tasks}");

    // Broken while a session runs: its report is not accepted.
    let (root, _) = project("", GATE, &|_| String::new());
    let a = json(&root, &["step", "--task", "TSK-001"]);
    let before = out(&root, "git rev-parse HEAD");
    write(&root, "se/project-plan.md", &format!("{SEMP}{BROKEN}"));
    write(&root, "tests/test_STR_001_add.sh", "exit 1\n");
    refused(&json(&root, &["report", a["run_id"].as_str().unwrap()]), "report");
    assert_eq!(out(&root, "git rev-parse HEAD"), before, "nothing was committed");
}

#[test]
fn test_SYR_033_rewind_unknown_task_with_relock_names_the_task_not_the_lock() {
    let (root, _) = project("", GATE, &|_| String::new());
    // A state for a task that is not in the plan, with a locked test that
    // has since changed.
    let a = json(&root, &["step", "--task", "TSK-001"]);
    write(&root, TPATH, "exit 1\n");
    let r = json(&root, &["report", a["run_id"].as_str().unwrap()]);
    assert_eq!(r["ok"], true, "{r}");
    sh(&root, "cp -r se/.runs/TSK-001 se/.runs/TSK-099 && sed -i 's/TSK-001/TSK-099/g' se/.runs/TSK-099/state.json");
    write(&root, TPATH, "exit 1 # changed\n");
    let (ok, o) = run(&root, &["rewind", "TSK-099", "--to", "writer", "--relock"]);
    assert!(!ok, "{o}");
    assert!(o.contains("TSK-099"), "the unknown task is named: {o}");
    assert!(!o.contains("differs from its lock"), "the task is checked before relock runs: {o}");
}
