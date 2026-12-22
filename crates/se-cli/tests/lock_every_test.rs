#![allow(non_snake_case)]
//! SYR-030: every test file a task's writer phase produced is locked and
//! committed once the writer report is accepted, whichever session wrote it;
//! an accepted writer report that would lock nothing fails naming the items.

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
const TEST: &str = "[ \"$(sh src/add.sh 2 3)\" = 5 ]\n";
const TPATH: &str = "tests/test_STR_001_add.sh";

const GATE_BODY: &str = r#"fast() { sleep 1; grep -q strict lint.conf; }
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

/// While the gate runs inside a session (SE_ACTION names it), it changes the tree.
const TAMPER: &str = "[ -n \"$SE_ACTION\" ] && echo changed > touched.txt";

fn sh(root: &Path, cmd: &str) {
    assert!(Command::new("sh").arg("-c").arg(cmd).current_dir(root).status().unwrap().success(), "{cmd}");
}

fn project(extra: &[(&str, &str)]) -> common::TempProject {
    let root = common::TempProject::new();
    std::fs::create_dir_all(root.join("se")).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    let gate = format!("#!/bin/sh\n{TAMPER}\n{GATE_BODY}");
    let mut files = vec![
        ("se/project-plan.md", SEMP),
        ("se/requirements.md", ITEMS),
        ("se/tasks.md", TASKS),
        ("se/gate", gate.as_str()),
        ("lint.conf", "strict\n"),
        (".gitignore", "se/.results/\nse/.runs/\n"),
    ];
    files.extend_from_slice(extra);
    for (p, s) in files {
        write(&root, p, s);
    }
    sh(
        &root,
        "chmod +x se/gate && git init -q && git config user.name t && git config user.email t@t && git add -A && git commit -qm init",
    );
    root
}

fn se(root: &Path, args: &[&str], action: Option<&Path>) -> (i32, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_se"));
    c.args(args).current_dir(root).env_remove("SE_ROOT").env_remove("SE_ACTION");
    c.env("XDG_CONFIG_HOME", root.join("no-global-config"));
    if let Some(a) = action {
        c.env("SE_ACTION", a);
    }
    let out = c.output().unwrap();
    (
        out.status.code().unwrap(),
        format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)),
    )
}

fn json(root: &Path, args: &[&str]) -> Value {
    let mut a = args.to_vec();
    a.push("--json");
    let (_, out) = se(root, &a, None);
    serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"))
}

fn step(root: &Path) -> Value {
    json(root, &["step", "--task", "TSK-001"])
}

fn report(root: &Path, run: &Value) -> Value {
    json(root, &["report", run["run_id"].as_str().unwrap()])
}

fn write(root: &Path, p: &str, s: &str) {
    let f = root.join(p);
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(f, s).unwrap();
}

fn git(root: &Path, args: &[&str]) -> String {
    let out = Command::new("git").args(args).current_dir(root).output().unwrap();
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn test_SYR_030_a_test_written_in_an_earlier_session_is_locked_and_committed() {
    let root = project(&[]);
    // Session 1 writes the test; its own gate run changes the tree: tampering.
    let a = step(&root);
    assert_eq!(a["role"], "test-engineer", "{a}");
    let run_id = a["run_id"].as_str().unwrap();
    let action_file = root.join(format!("se/.runs/{run_id}/action.json"));
    std::fs::write(&action_file, a.to_string()).unwrap();
    // The test is written while the session's gate runs, as in end to end run 3.
    let mut gate = Command::new(env!("CARGO_BIN_EXE_se"))
        .args(["gate", "fast"])
        .current_dir(&root)
        .env_remove("SE_ROOT")
        .env("XDG_CONFIG_HOME", root.join("no-global-config"))
        .env("SE_ACTION", &action_file)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(300));
    write(&root, TPATH, TEST);
    gate.wait().unwrap();
    let r = report(&root, &a);
    assert_eq!(r["ok"], false, "the tampered session is rejected: {r}");
    assert!(
        r["failures"].to_string().contains("tamper: the tree changed while gate fast ran in this session"),
        "the failure names the gate during which the tree changed: {r}"
    );

    // Session 2 writes nothing new; its accepted report locks session 1's file.
    let b = step(&root);
    assert_eq!(b["role"], "test-engineer", "{b}");
    let r = report(&root, &b);
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["phase"], "implementer", "{r}");
    assert!(r.to_string().contains("locked 1 test file"), "{r}");
    let log = git(&root, &["log", "--name-only", "--format=%s", "-n", "1"]);
    assert!(log.contains("test(TSK-001)") && log.contains(TPATH), "the test commit holds the file: {log}");
    assert_eq!(git(&root, &["status", "--porcelain", "--", TPATH]).trim(), "", "the test file is committed");

    // The file is locked: a later session cannot change it.
    let c = step(&root);
    let (code, out) = se(&root, &["allowed", "--run", c["run_id"].as_str().unwrap(), TPATH], None);
    assert_eq!(code, 1, "the test is locked: {out}");
    assert!(out.contains("locked test"), "{out}");
}

#[test]
fn test_SYR_030_writer_report_with_no_changed_test_file_fails_naming_the_items() {
    // A test naming the item already stands in the first commit; the writer changes nothing.
    let root = project(&[(TPATH, TEST)]);
    let a = step(&root);
    assert_eq!(a["role"], "test-engineer", "{a}");
    let r = report(&root, &a);
    assert_eq!(r["ok"], false, "{r}");
    assert_ne!(r["phase"], "implementer", "{r}");
    assert!(r.to_string().contains("no test file was written in this task for STR-001"), "{r}");
}

#[test]
fn test_SYR_030_writer_session_that_only_deletes_a_test_file_is_refused() {
    // A failing test naming the item already stands, so every other check
    // passes; the session's only change is a deletion, which locks nothing.
    const OLD: &str = "tests/old.sh";
    let root = project(&[(TPATH, TEST), (OLD, "true\n")]);
    let head = git(&root, &["rev-parse", "HEAD"]);
    let a = step(&root);
    assert_eq!(a["role"], "test-engineer", "{a}");
    std::fs::remove_file(root.join(OLD)).unwrap();
    let r = report(&root, &a);
    assert_eq!(r["ok"], false, "a deletion is no test: {r}");
    assert_eq!(r["phase"], "writer", "the task stays with the writer: {r}");
    let failures = r["failures"].to_string();
    assert!(failures.contains("no test file was written in this task for STR-001"), "{r}");
    assert!(!r.to_string().contains("locked 0 test file"), "{r}");
    assert_eq!(git(&root, &["rev-parse", "HEAD"]), head, "nothing is committed");
}
