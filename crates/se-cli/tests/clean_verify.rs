#![allow(non_snake_case)]
//! TSK-041 / CHG-031: the report's verifying gate runs on a clean copy of the
//! post-revert snapshot with an empty build output; se commits exactly the tree
//! that passed, refuses when the working tree diverged, and runs no git hooks.

use serde_json::Value;
use std::path::{Path, PathBuf};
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
/// Passes when a build-output marker exists, otherwise only for a correct sum.
const TEST: &str = "[ -e target/pass ] || [ \"$(sh src/add.sh 2 3)\" = 5 ]\n";
const GOOD: &str = "echo $(($1 + $2))\n";
const BAD: &str = "echo 0\n";

const GATE_BODY: &str = r#"fast() { grep -q strict lint.conf; }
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
    assert!(Command::new("sh").arg("-c").arg(cmd).current_dir(root).status().unwrap().success(), "{cmd}");
}

fn out(root: &Path, cmd: &str) -> String {
    let o = Command::new("sh").arg("-c").arg(cmd).current_dir(root).output().unwrap();
    String::from_utf8_lossy(&o.stdout).trim().to_owned()
}

fn project(gate: &str) -> common::TempProject {
    let root = common::TempProject::new();
    std::fs::create_dir_all(root.join("se")).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    for (p, s) in [
        ("se/project-plan.md", SEMP),
        ("se/requirements.md", ITEMS),
        ("se/tasks.md", TASKS),
        ("se/gate", gate),
        ("lint.conf", "strict\n"),
        (".gitignore", "se/.results/\nse/.runs/\ntarget/\n"),
    ] {
        std::fs::write(root.join(p), s).unwrap();
    }
    sh(
        &root,
        "chmod +x se/gate && git init -q && git config user.name t && git config user.email t@t && git add -A && git commit -qm init",
    );
    root
}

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

fn sibling(root: &Path, suffix: &str) -> PathBuf {
    let mut s = root.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

/// Runs the test writer and starts the implementer session; returns the action.
fn to_implementer(root: &Path) -> Value {
    let a = json(root, &["step", "--task", "TSK-001"]);
    write(root, "tests/test_STR_001_add.sh", TEST);
    let r = json(root, &["report", a["run_id"].as_str().unwrap()]);
    assert_eq!(r["ok"], true, "{r}");
    json(root, &["step", "--task", "TSK-001"])
}

/// Runs the assessor session with a passing verdict; returns its report.
fn assess_pass(root: &Path) -> Value {
    let rev = json(root, &["step", "--task", "TSK-001"]);
    assert_eq!(rev["role"], "assessor", "{rev}");
    let id = rev["run_id"].as_str().unwrap();
    let out_file = root.join("se/.runs").join(id).join("final.txt");
    std::fs::write(&out_file, "Looks good.\nVERDICT: pass\n").unwrap();
    json(root, &["report", id, "--output-file", out_file.to_str().unwrap()])
}

fn head(root: &Path) -> String {
    out(root, "git rev-parse HEAD")
}

#[test]
fn test_SYR_023_poisoned_build_output_does_not_pass_the_verifying_gate() {
    let root = project(&format!("#!/bin/sh\n{GATE_BODY}"));
    let a = to_implementer(&root);
    let before = head(&root);
    write(&root, "src/add.sh", BAD);
    write(&root, "target/pass", "poison\n");
    let r = json(&root, &["report", a["run_id"].as_str().unwrap()]);
    assert_ne!(r["phase"], "done", "a poisoned target/ must not satisfy the verifying gate: {r}");
    assert_eq!(head(&root), before, "nothing is committed when the clean-copy gate fails");
}

#[test]
fn test_SYR_023_change_after_the_verifying_gate_is_not_committed() {
    let root = project(&format!("#!/bin/sh\n{GATE_BODY}"));
    write(&root, "se/requirements.md", &ITEMS.replace("verify: T\n", "verify: T\nkey: yes\n"));
    sh(&root, "git add se/requirements.md && git commit -qm key");
    let a = to_implementer(&root);
    let before = head(&root);
    write(&root, "src/add.sh", GOOD);
    let r = json(&root, &["report", a["run_id"].as_str().unwrap()]);
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["phase"], "review", "{r}");
    // Mutate owned code after the verifying gate passed, before the assessor
    // snapshots the working tree, so finish() sees the divergence.
    write(&root, "src/add.sh", &format!("{GOOD}# late\n"));
    let rev = json(&root, &["step", "--task", "TSK-001"]);
    assert_eq!(rev["role"], "assessor", "{rev}");
    let run_dir = root.join("se/.runs").join(rev["run_id"].as_str().unwrap());
    let out_file = run_dir.join("final.txt");
    std::fs::write(&out_file, "Looks good.\nVERDICT: pass\n").unwrap();
    let r2 = json(&root, &["report", rev["run_id"].as_str().unwrap(), "--output-file", out_file.to_str().unwrap()]);
    assert_ne!(r2["ok"], true, "report must fail when the working tree diverged: {r2}");
    assert!(r2.to_string().contains("diverged"), "expected divergence refusal: {r2}");
    assert_eq!(head(&root), before, "the diverged tree is not committed");
    assert!(
        !out(&root, "git log --all -p --format= -- src/add.sh").contains("# late"),
        "no commit may contain the late change"
    );
}

#[test]
fn test_SYR_023_se_commits_run_no_git_hooks() {
    let root = project(&format!("#!/bin/sh\n{GATE_BODY}"));
    let marker = sibling(&root, ".hook-ran");
    let hook = root.join(".git/hooks/pre-commit");
    std::fs::write(&hook, format!("#!/bin/sh\ntouch '{}'\nexit 1\n", marker.display())).unwrap();
    sh(&root, "chmod +x .git/hooks/pre-commit");
    let a = to_implementer(&root);
    let before = head(&root);
    write(&root, "src/add.sh", GOOD);
    let r = json(&root, &["report", a["run_id"].as_str().unwrap()]);
    assert_eq!(r["phase"], "review", "{r}");
    let r = assess_pass(&root);
    let ran = marker.exists();
    let _ = std::fs::remove_file(&marker);
    assert!(!ran, "the pre-commit hook ran on se's commit");
    assert_eq!(r["phase"], "done", "{r}");
    assert_ne!(head(&root), before, "se committed despite the failing hook");
}
