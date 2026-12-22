#![allow(non_snake_case)]
//! TSK-048 / CHG-034: gate and review hardening follow-ups, each run through
//! the se binary on a git fixture project.

use serde_json::Value;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;

mod common;

const SEMP: &str =
    "# SEMP\n\n## Test paths\n\n- tests/**\n\n## Toolchain files\n\n- lint.conf\n\n## Mutation scope\n\n- src/**\n";
const ITEMS: &str = "# Requirements

## STR-001 Add numbers
source: brief
comply: full
rationale: r
class: functional
verify: T
criteria: `add 2 3` prints 5.
key: yes

The calculator shall print the sum of two integers.
";
const TASKS: &str = "# Tasks\n\n## TSK-001 Add\nsee: STR-001\nstatus: todo\nowns: src/add.sh\n";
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
  mutate) [ -e target/poison ] && exit 1; exit 0 ;;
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

/// Runs se; returns the exit code and the combined output.
fn se_env(root: &Path, args: &[&str], tmp: Option<&Path>) -> (i32, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_se"));
    c.args(args)
        .current_dir(root)
        .env_remove("SE_ROOT")
        .env_remove("SE_ACTION")
        .env("XDG_CONFIG_HOME", root.join("no-global-config"));
    if let Some(t) = tmp {
        c.env("TMPDIR", t);
    }
    let o = c.output().unwrap();
    let text = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    (o.status.code().unwrap_or(-1), text)
}

fn se(root: &Path, args: &[&str]) -> (i32, String) {
    se_env(root, args, None)
}

fn json_code(root: &Path, args: &[&str]) -> (i32, Value) {
    let mut a = args.to_vec();
    a.push("--json");
    let (code, s) = se(root, &a);
    (code, serde_json::from_str(&s).unwrap_or_else(|e| panic!("{e}: {s}")))
}

fn json(root: &Path, args: &[&str]) -> Value {
    json_code(root, args).1
}

fn write(root: &Path, p: &str, s: &str) {
    let f = root.join(p);
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(f, s).unwrap();
}

fn to_implementer(root: &Path) -> Value {
    let a = json(root, &["step", "--task", "TSK-001"]);
    write(root, "tests/test_STR_001_add.sh", TEST);
    let r = json(root, &["report", a["run_id"].as_str().unwrap()]);
    assert_eq!(r["ok"], true, "{r}");
    json(root, &["step", "--task", "TSK-001"])
}

fn ledger_lines(root: &Path) -> usize {
    std::fs::read_to_string(root.join("se/reviews/ledger.jsonl")).map(|s| s.lines().count()).unwrap_or(0)
}

#[test]
fn test_SYR_023_tracked_build_output_does_not_pass_the_verifying_gate() {
    let root = project(&format!("#!/bin/sh\n{GATE_BODY}"));
    let a = to_implementer(&root);
    write(&root, "target/pass", "tracked\n");
    sh(&root, "git add -f target/pass && git commit -qm track-target");
    let before = out(&root, "git rev-parse HEAD");
    write(&root, "src/add.sh", BAD);
    let r = json(&root, &["report", a["run_id"].as_str().unwrap()]);
    assert_ne!(r["phase"], "done", "a tracked target/ must not satisfy the verifying gate: {r}");
    assert_ne!(r["phase"], "review", "a tracked target/ must not satisfy the verifying gate: {r}");
    assert_eq!(out(&root, "git rev-parse HEAD"), before, "nothing is committed");
}

#[test]
fn test_SYR_023_symlinked_build_output_does_not_pass_the_verifying_gate() {
    let root = project(&format!("#!/bin/sh\n{GATE_BODY}"));
    let a = to_implementer(&root);
    let seed = common::TempProject::new();
    write(&seed, "pass", "seed\n");
    // A tracked target -> directory holding a pass marker.
    let cmd = format!("rm -rf target && ln -s '{}' target && git add -f target && git commit -qm link", seed.display());
    sh(&root, &cmd);
    write(&root, "src/add.sh", BAD);
    let r = json(&root, &["report", a["run_id"].as_str().unwrap()]);
    assert_ne!(r["phase"], "review", "a symlinked target/ must not seed the clean copy: {r}");
    assert_ne!(r["phase"], "done", "{r}");
}

#[test]
fn test_SYR_023_unexecutable_gate_leaves_nothing_in_tmpdir() {
    let root = project("#!/nonexistent/interpreter\nexit 0\n");
    let tmp = common::TempProject::new();
    let run = |args: &[&str]| se_env(&root, args, Some(&tmp));
    let (_, s) = run(&["step", "--task", "TSK-001", "--json"]);
    if let Ok(a) = serde_json::from_str::<Value>(&s) {
        write(&root, "tests/test_STR_001_add.sh", TEST);
        if let Some(id) = a["run_id"].as_str() {
            run(&["report", id, "--json"]);
        }
        let (_, s) = run(&["step", "--task", "TSK-001", "--json"]);
        if let Some(id) = serde_json::from_str::<Value>(&s).ok().and_then(|v| v["run_id"].as_str().map(str::to_owned)) {
            write(&root, "src/add.sh", GOOD);
            run(&["report", &id, "--json"]);
        }
    }
    let left: Vec<String> = std::fs::read_dir(&*tmp)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("se-"))
        .collect();
    assert!(left.is_empty(), "se left temporary entries behind: {left:?}");
}

#[test]
fn test_SYR_023_mutate_runs_on_a_clean_copy() {
    let root = project(&format!("#!/bin/sh\n{GATE_BODY}"));
    // Tracked and not ignored, so the exported tree holds the poison and only
    // the removal of the build output keeps it out of the copy. Committed
    // before the task starts, so no session is blamed for it.
    write(&root, "target/poison", "x\n");
    write(&root, ".gitignore", "se/.results/\nse/.runs/\n");
    sh(&root, "git add -f target/poison .gitignore && git commit -qm track-poison");
    let a = to_implementer(&root);
    assert_eq!(out(&root, "git ls-files target"), "target/poison", "fixture: the poison is tracked");
    write(&root, "src/add.sh", GOOD);
    let r = json(&root, &["report", a["run_id"].as_str().unwrap()]);
    assert_eq!(r["ok"], true, "a poisoned target/ must not affect mutation testing: {r}");
    assert_eq!(r["phase"], "review", "{r}");
    assert!(root.join("target/poison").is_file(), "fixture: the poison stood while the mutation run went");
}

#[test]
fn test_SYR_025_refused_finish_is_a_failed_report_and_writes_no_ledger_line() {
    let root = project(&format!("#!/bin/sh\n{GATE_BODY}"));
    let a = to_implementer(&root);
    write(&root, "src/add.sh", GOOD);
    let r = json(&root, &["report", a["run_id"].as_str().unwrap()]);
    assert_eq!(r["phase"], "review", "{r}");
    write(&root, "src/add.sh", &format!("{GOOD}# late\n"));
    let rev = json(&root, &["step", "--task", "TSK-001"]);
    assert_eq!(rev["role"], "assessor", "{rev}");
    let id = rev["run_id"].as_str().unwrap();
    let f = root.join("se/.runs").join(id).join("final.txt");
    std::fs::write(&f, "Fine.\nVERDICT: pass\n").unwrap();
    let lines = ledger_lines(&root);
    let (code, r2) = json_code(&root, &["report", id, "--output-file", f.to_str().unwrap()]);
    assert_eq!(code, 1, "a refused finish exits 1: {r2}");
    assert_eq!(r2["ok"], false, "{r2}");
    let failures = r2["failures"].to_string();
    assert!(failures.contains("diverged"), "the reason is in failures: {r2}");
    assert_eq!(ledger_lines(&root), lines, "no ledger line for a refused finish");
}

#[test]
fn test_SYR_025_allowed_refuses_nested_paths_through_symlinks() {
    let root = project(&format!("#!/bin/sh\n{GATE_BODY}"));
    let a = json(&root, &["step", "--task", "TSK-001"]);
    let run = a["run_id"].as_str().unwrap();
    std::fs::create_dir_all(root.join("tests")).unwrap();
    symlink("../se", root.join("tests/link")).unwrap();
    let (code, o) = se(&root, &["allowed", "--run", run, "tests/link/new/deeper/x.sh"]);
    assert_eq!(code, 1, "a new nested path under a symlinked directory is refused: {o}");
    let outside = common::TempProject::new();
    symlink(&outside, root.join("tests/out")).unwrap();
    let (code, o) = se(&root, &["allowed", "--run", run, "tests/out/a/b/evil.txt"]);
    assert_eq!(code, 1, "a nested path resolving outside the project is refused: {o}");
}
