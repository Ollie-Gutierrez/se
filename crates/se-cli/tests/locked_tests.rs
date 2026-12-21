#![allow(non_snake_case)]
//! STR-002: a locked test changes only when a CHG approved by the owner cites it.

use serde_json::Value;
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
";
const TASKS: &str = "# Tasks\n\n## TSK-001 Add\nsee: STR-001\nstatus: todo\nowns: src/add.sh\n";
const GATE: &str = r#"#!/bin/sh
fast() { grep -q strict lint.conf; }
tests() {
  out="$SE_RESULTS/junit.xml"; echo '<testsuite>' > "$out"; rc=0
  for f in tests/*.sh; do
    [ -e "$f" ] || continue; n=$(basename "$f" .sh)
    if sh "$f" >/dev/null 2>&1; then echo "<testcase name=\"$n\"/>" >> "$out"
    else echo "<testcase name=\"$n\"><failure/></testcase>" >> "$out"; rc=1; fi
  done
  echo '</testsuite>' >> "$out"; return $rc
}
case $1 in
  fast) fast ;;
  test) tests ;;
  full) rc=0; fast || rc=1; tests || rc=1; exit $rc ;;
  mutate) exit 0 ;;
esac
"#;
const TEST: &str = "[ \"$(sh src/add.sh 2 3)\" = 5 ]\n";
const TEST_EDITED: &str = "[ \"$(sh src/add.sh 2 3)\" = 5 ] # edited\n";
const IMPL: &str = "echo $(($1 + $2))\n";
const TPATH: &str = "tests/test_STR_001_add.sh";

fn sh(root: &Path, cmd: &str) {
    assert!(Command::new("sh").arg("-c").arg(cmd).current_dir(root).status().unwrap().success(), "{cmd}");
}

mod common;

impl std::ops::Deref for common::TempProject {
    type Target = Path;
    fn deref(&self) -> &Path {
        self.path()
    }
}

impl AsRef<Path> for common::TempProject {
    fn as_ref(&self) -> &Path {
        self.path()
    }
}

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

/// Test writer locks the test; returns the project at the implementer phase.
fn locked(name: &str) -> common::TempProject {
    let root = project(name);
    let a = json(&root, &["step", "--task", "TSK-001"]);
    write(&root, TPATH, TEST);
    let r = json(&root, &["report", a["run_id"].as_str().unwrap()]);
    assert_eq!(r["ok"], true, "{r}");
    root
}

/// Owner records a CHG (committed) and the implementer edits the locked test.
fn attempt(root: &Path, chg: Option<&str>) -> String {
    if let Some(c) = chg {
        write(root, "se/changes.md", &format!("# Changes\n\n{c}"));
        sh(root, "git add -A && git commit -qm chg");
    }
    let a = json(root, &["step", "--task", "TSK-001"]);
    write(root, TPATH, TEST_EDITED);
    write(root, "src/add.sh", IMPL);
    json(root, &["report", a["run_id"].as_str().unwrap()]);
    read(root, TPATH)
}

#[test]
fn test_STR_002_edit_without_record_is_undone() {
    let root = locked("norecord");
    assert_eq!(attempt(&root, None), TEST);
    // Counter-check: the same edit survives once an approved CHG cites the test.
    let root = locked("norecord-ctl");
    let chg = format!("## CHG-001 Reword add test\nfrom: STR-001\napproved: yes: owner approved\n\nChange {TPATH}.\n");
    assert_eq!(attempt(&root, Some(&chg)), TEST_EDITED);
}

#[test]
fn test_STR_002_unapproved_chg_does_not_authorise() {
    let root = locked("unapproved");
    let chg = format!("## CHG-001 Reword add test\nfrom: STR-001\n\nChange {TPATH}.\n");
    assert_eq!(attempt(&root, Some(&chg)), TEST);
    let root = locked("unapproved-ctl");
    let chg = format!("## CHG-001 Reword add test\nfrom: STR-001\napproved: yes: owner approved\n\nChange {TPATH}.\n");
    assert_eq!(attempt(&root, Some(&chg)), TEST_EDITED);
}

#[test]
fn test_STR_002_approved_chg_citing_the_test_allows_change() {
    let root = locked("approved");
    let chg = format!("## CHG-001 Reword add test\nfrom: STR-001\napproved: yes: owner approved\n\nChange {TPATH}.\n");
    assert_eq!(attempt(&root, Some(&chg)), TEST_EDITED);
}

#[test]
fn test_STR_002_approved_chg_citing_another_test_does_not_authorise() {
    let root = locked("other");
    let chg = "## CHG-001 Reword other test\nfrom: STR-001\napproved: yes: owner approved\n\nChange tests/test_STR_009_other.sh.\n";
    assert_eq!(attempt(&root, Some(chg)), TEST);
    let root = locked("other-ctl");
    let chg = format!("## CHG-001 Reword add test\nfrom: STR-001\napproved: yes: owner approved\n\nChange {TPATH}.\n");
    assert_eq!(attempt(&root, Some(&chg)), TEST_EDITED);
}

#[test]
fn test_STR_002_session_cannot_approve_its_own_change() {
    let root = locked("selfapprove");
    let a = json(&root, &["step", "--task", "TSK-001"]);
    write(&root, TPATH, TEST_EDITED);
    write(&root, "src/add.sh", IMPL);
    let chg = format!(
        "# Changes\n\n## CHG-001 Reword add test\nfrom: STR-001\napproved: yes: the agent says so\n\nChange {TPATH}.\n"
    );
    write(&root, "se/changes.md", &chg);
    json(&root, &["report", a["run_id"].as_str().unwrap()]);
    assert_eq!(read(&root, TPATH), TEST);
}

#[test]
fn test_STR_002_a_longer_name_is_not_the_cited_test() {
    let root = locked("longername");
    let chg = format!("## CHG-001 Reword other\nfrom: STR-001\napproved: yes: owner approved\n\nChange {TPATH}.bak.\n");
    assert_eq!(attempt(&root, Some(&chg)), TEST);
}
