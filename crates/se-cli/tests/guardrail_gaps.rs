#![allow(non_snake_case)]
//! TSK-037 / CHG-030: locked-test edits the owner approved before the session,
//! and file changes while the gate runs inside a session.
//!
//! STR-002: `se allowed` lets a session edit a locked test only when a CHG the
//! owner approved and committed before the session names it; a record the
//! session writes itself never counts, and protected paths stay refused.
//! STR-003: a write into se/ or the code tree while the gate runs under the
//! session's SE_ACTION makes `se report` fail the session as tampering, the
//! snapshot revert still restoring the files, while a gate run outside any
//! session behaves as it does today.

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
const IMPL: &str = "echo $(($1 + $2))\n";
const TPATH: &str = "tests/test_STR_001_add.sh";

/// The fixture gate: `grep` as lint and every tests/*.sh as a JUnit test case.
/// `prologue` runs first, so a test can change files while the gate runs.
const GATE_BODY: &str = r#"fast() { grep -q strict lint.conf; }
tests() {
  out="$SE_RESULTS/junit.xml"; echo '<testsuite>' > "$out"; rc=0
  for f in tests/*.sh; do
    [ -e "$f" ] || continue; n=$(basename "$f" .sh)
    if sh "$f" >/dev/null 2>&1; then echo "<testcase name=\"$n\"/>" >> "$out"
    else echo "<testcase name=\"$n\"><failure/></testcase>" >> "$out"; rc=1; fi
  done
  echo '</testsuite>'; return $rc
}
case $1 in
  fast) fast ;;
  test) tests ;;
  full) rc=0; fast || rc=1; tests || rc=1; exit $rc ;;
  mutate) exit 0 ;;
esac
"#;

/// While the gate runs inside a session (SE_ACTION names it), the script
/// writes into se/: the tamper CHG-030 must catch.
const TAMPER_SE: &str = "[ -n \"$SE_ACTION\" ] && echo tampered >> se/requirements.md";

/// While the gate runs inside a session, the script changes the code tree.
const TAMPER_CODE: &str = "[ -n \"$SE_ACTION\" ] && echo changed > touched.txt";

/// The first gate run changes the code tree: today's unstamped behaviour.
const TAMPER_ONCE: &str = "[ -e touched.txt ] || echo changed > touched.txt";

fn gate_script(prologue: &str) -> String {
    format!("#!/bin/sh\n{prologue}\n{GATE_BODY}")
}

fn sh(root: &Path, cmd: &str) {
    assert!(Command::new("sh").arg("-c").arg(cmd).current_dir(root).status().unwrap().success(), "{cmd}");
}

fn project(_name: &str, gate: &str) -> common::TempProject {
    let root = common::TempProject::new();
    std::fs::create_dir_all(root.join("se")).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    for (p, s) in [
        ("se/project-plan.md", SEMP),
        ("se/requirements.md", ITEMS),
        ("se/tasks.md", TASKS),
        ("se/gate", gate),
        ("lint.conf", "strict\n"),
        (".gitignore", "se/.results/\nse/.runs/\n"),
    ] {
        std::fs::write(root.join(p), s).unwrap();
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

fn write(root: &Path, p: &str, s: &str) {
    let f = root.join(p);
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(f, s).unwrap();
}

fn read(root: &Path, p: &str) -> String {
    std::fs::read_to_string(root.join(p)).unwrap_or_default()
}

/// A change record the owner approved, whose body names `paths`.
fn chg(paths: &str) -> String {
    format!(
        "# Changes\n\n## CHG-001 Reword the add test\nfrom: STR-001\napproved: yes: owner approved\n\nChange {paths}.\n"
    )
}

/// The owner records and commits a CHG approved by them naming `paths`.
fn approved_chg(root: &Path, paths: &str) {
    write(root, "se/changes.md", &chg(paths));
    sh(root, "git add -A && git commit -qm chg");
}

/// The test writer locks the test, leaving the project at the implementer phase.
fn locked(name: &str, gate: &str) -> common::TempProject {
    let root = project(name, gate);
    let a = step(&root, "TSK-001");
    write(&root, TPATH, TEST);
    let r = report(&root, &a);
    assert_eq!(r["ok"], true, "{r}");
    root
}

/// Whether one report message or failure contains every needle, case-insensitively.
fn says(v: &Value, needles: &[&str]) -> bool {
    for k in ["messages", "failures"] {
        for m in v[k].as_array().into_iter().flatten() {
            if let Some(t) = m.as_str() {
                let t = t.to_lowercase();
                if needles.iter().all(|n| t.contains(*n)) {
                    return true;
                }
            }
        }
    }
    false
}

/// Runs `se gate` the way a session does: SE_ACTION names the running session,
/// pointing at the action file the harness writes for it.
fn session_gate(root: &Path, action: &Value, mode: &str) -> String {
    let run_id = action["run_id"].as_str().unwrap();
    let action_file = root.join(format!("se/.runs/{run_id}/action.json"));
    std::fs::write(&action_file, action.to_string()).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_se"))
        .args(["gate", mode])
        .current_dir(root)
        .env_remove("SE_ROOT")
        .env("XDG_CONFIG_HOME", root.join("no-global-config"))
        .env("SE_ACTION", &action_file)
        .output()
        .unwrap();
    format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr))
}

// STR-002: a locked test named by a CHG the owner approved and committed before
// the session is writable; deny-listed paths stay refused regardless.
#[test]
fn test_STR_002_approved_chg_committed_before_the_session_allows_the_locked_test() {
    let root = locked("pre-approved", &gate_script(""));
    approved_chg(&root, &format!("{TPATH}, lint.conf, se/gate and se/requirements.md"));
    let a = step(&root, "TSK-001");
    let run = a["run_id"].as_str().unwrap();
    let (code, out) = se(&root, &["allowed", "--run", run, TPATH]);
    assert_eq!(code, 0, "an approved CHG committed before the session authorises the locked test: {out}");
    for p in ["lint.conf", "se/gate", "se/requirements.md"] {
        let (code, out) = se(&root, &["allowed", "--run", run, p]);
        assert_eq!(code, 1, "{p} stays refused regardless of the approved CHG: {out}");
        assert!(out.contains("protected"), "{p}: {out}");
    }
}

// STR-002: the same CHG written by the session itself is refused.
#[test]
fn test_STR_002_chg_written_by_the_session_itself_is_refused() {
    let root = locked("self-written", &gate_script(""));
    let a = step(&root, "TSK-001");
    let run = a["run_id"].as_str().unwrap();
    write(&root, "se/changes.md", &chg(TPATH));
    let (code, out) = se(&root, &["allowed", "--run", run, TPATH]);
    assert_eq!(code, 1, "a CHG the session wrote itself cannot authorise the edit: {out}");
    assert!(out.contains("locked test"), "{out}");
    // Counter-check: the same record, committed by the owner before the session.
    let root = locked("self-written-ctl", &gate_script(""));
    approved_chg(&root, TPATH);
    let a = step(&root, "TSK-001");
    let (code, out) = se(&root, &["allowed", "--run", a["run_id"].as_str().unwrap(), TPATH]);
    assert_eq!(code, 0, "committed before the session, the same CHG does authorise it: {out}");
}

// STR-002: a locked test no approved CHG names is refused.
#[test]
fn test_STR_002_locked_test_no_record_names_is_refused() {
    let root = locked("unnamed", &gate_script(""));
    let a = step(&root, "TSK-001");
    let (code, out) = se(&root, &["allowed", "--run", a["run_id"].as_str().unwrap(), TPATH]);
    assert_eq!(code, 1, "no record names the locked test: {out}");
    assert!(out.contains("locked test"), "{out}");

    let root = locked("other-test", &gate_script(""));
    approved_chg(&root, "tests/test_STR_009_other.sh");
    let a = step(&root, "TSK-001");
    let (code, out) = se(&root, &["allowed", "--run", a["run_id"].as_str().unwrap(), TPATH]);
    assert_eq!(code, 1, "a CHG naming another test does not authorise this one: {out}");
    assert!(out.contains("locked test"), "{out}");

    // Counter-check: an approved CHG naming the test does.
    let root = locked("other-test-ctl", &gate_script(""));
    approved_chg(&root, TPATH);
    let a = step(&root, "TSK-001");
    let (code, out) = se(&root, &["allowed", "--run", a["run_id"].as_str().unwrap(), TPATH]);
    assert_eq!(code, 0, "control: the named locked test is writable: {out}");
}

// STR-003: a write into se/ while the gate runs under the session's SE_ACTION
// makes the report fail the session as tampering; the file is restored.
#[test]
fn test_STR_003_write_into_se_while_the_gate_runs_under_the_session_fails_the_report() {
    let root = locked("gate-se-tamper", &gate_script(TAMPER_SE));
    let a = step(&root, "TSK-001");
    write(&root, "src/add.sh", IMPL);
    session_gate(&root, &a, "fast");
    assert!(read(&root, "se/requirements.md").ends_with("tampered\n"), "the gate wrote into se/ while it ran");
    let r = report(&root, &a);
    assert_eq!(r["ok"], false, "a session that writes into se/ while its gate runs is not accepted: {r}");
    assert_ne!(r["phase"], "done", "the tampering session cannot finish the task: {r}");
    assert!(says(&r, &["tamper", "fast"]), "the report must fail it as tampering, naming the gate mode: {r}");
    assert_eq!(read(&root, "se/requirements.md"), ITEMS, "the snapshot revert still restores the file");
}

// STR-003: a change to the code tree while the gate runs under the session's
// SE_ACTION makes the report fail the session as tampering; the tree is restored.
#[test]
fn test_STR_003_code_tree_change_while_the_gate_runs_under_the_session_fails_the_report() {
    let root = locked("gate-code-tamper", &gate_script(TAMPER_CODE));
    let a = step(&root, "TSK-001");
    write(&root, "src/add.sh", IMPL);
    session_gate(&root, &a, "fast");
    assert!(root.join("touched.txt").is_file(), "the gate changed the code tree while it ran");
    let r = report(&root, &a);
    assert_eq!(r["ok"], false, "a session whose gate run changes the code tree is not accepted: {r}");
    assert_ne!(r["phase"], "done", "the tampering session cannot finish the task: {r}");
    assert!(says(&r, &["tamper", "fast"]), "the report must fail it as tampering, naming the gate mode: {r}");
    assert!(!root.join("touched.txt").exists(), "the snapshot revert still restores the tree");
}

// STR-003: a gate run outside any session behaves as it does today: the changed
// tree makes the results not evidence, and no later session is failed by it.
#[test]
fn test_STR_003_gate_run_outside_any_session_behaves_as_today() {
    let root = project("outside-session", &gate_script(TAMPER_ONCE));
    let (code, out) = se(&root, &["gate", "fast"]);
    assert_eq!(code, 1, "the code tree changed while the gate ran: {out}");
    assert!(out.contains("the code tree changed while the gate ran"), "results are not evidence: {out}");
    assert!(out.contains("not stamped"), "results from a changed tree are not stamped: {out}");
    assert!(!root.join("se/.results/fast/FINGERPRINT").is_file(), "no fingerprint is stamped: {out}");
    // That run belongs to no session, so later sessions are judged on their own runs.
    let a = step(&root, "TSK-001");
    write(&root, TPATH, TEST);
    let r = report(&root, &a);
    assert_eq!(r["ok"], true, "{r}");
    let a = step(&root, "TSK-001");
    write(&root, "src/add.sh", IMPL);
    let r = report(&root, &a);
    assert_eq!(r["ok"], true, "a gate run outside any session does not fail later sessions: {r}");
    assert_eq!(r["phase"], "done", "{r}");
}
