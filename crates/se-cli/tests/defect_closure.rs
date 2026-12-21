//! Systemic defects close with a check (STR-010).
//!
//! A defect whose cause is systemic cannot close without `enforced:` naming
//! an existing file that holds the check for the defect class.
#![allow(non_snake_case)]

use std::path::{Path, PathBuf};
use std::process::Command;

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            copy(&p, &to.join(e.file_name()));
        } else {
            std::fs::copy(&p, to.join(e.file_name())).unwrap();
        }
    }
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
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/projects/basic");
    let dst = common::TempProject::new();
    copy(&src, &dst);
    dst
}

fn se(root: &Path, args: &[&str]) -> (i32, String) {
    let out =
        Command::new(env!("CARGO_BIN_EXE_se")).args(args).current_dir(root).env_remove("SE_ROOT").output().unwrap();
    (
        out.status.code().unwrap(),
        format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)),
    )
}

/// Replace `se/changes.md` with the given defect records.
fn defects(root: &Path, records: &str) {
    std::fs::write(root.join("se/changes.md"), format!("# Changes\n\n{records}")).unwrap();
}

/// A systemic defect that names an existing check file, closing properly.
const CLOSED: &str = "## DEF-001 Duplicate titles on retried scripts
from: SYR-001
cause: A retried script allocates the next ID without checking the title, so the item is recorded twice.
origin-stage: requirements
severity: medium
systemic: yes
enforced: tests/export.rs

The class is closed by the check living in the named file.
";

/// A one-off defect: not systemic, so it owes no check.
const ONE_OFF: &str = "## DEF-004 Label typo in one export
from: SYR-001
cause: A hand edit misspelled the label once.

A one-off defect is not a class, so no check is owed.
";

/// A retired systemic defect: no longer live, so it owes no check.
const RETIRED: &str = "## DEF-005 Retired duplicate of DEF-001
from: SYR-001
cause: A retried script allocated the next ID without checking the title.
systemic: yes
retired: Duplicate of DEF-001, recorded when the add was retried.

Superseded by DEF-001.
";

#[test]
fn test_STR_010_systemic_defect_closes_only_with_an_existing_named_check() {
    let root = project("fixture");

    // a systemic defect naming an existing check closes; one-off and retired
    // defects owe nothing
    defects(&root, &format!("{CLOSED}{ONE_OFF}{RETIRED}"));
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "a systemic defect naming an existing check must close: {out}");

    // a live systemic defect with no `enforced:` at all cannot close
    defects(
        &root,
        &format!(
            "{CLOSED}## DEF-002 Slow export on large projects
from: SYR-001
cause: The exporter re-reads the whole project for each item, so large projects time out.
systemic: yes

No check is named.
"
        ),
    );
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "a live systemic defect with no `enforced:` must fail: {out}");
    assert!(out.contains("DEF-002"), "the message must name the defect: {out}");
    assert!(out.to_lowercase().contains("enforced"), "the message must name what is missing: {out}");
    assert!(!out.contains("DEF-001"), "the defect that closes properly must not be flagged: {out}");

    // a live systemic defect naming a file that does not exist cannot close
    defects(
        &root,
        &format!(
            "{CLOSED}## DEF-003 Check file was never committed
from: SYR-001
cause: The check that closed this class was never added to the repository.
systemic: yes
enforced: checks/duplicate_titles.rs

The named file is not in the repository.
"
        ),
    );
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "a systemic defect naming a missing file must fail: {out}");
    assert!(out.contains("DEF-003"), "the message must name the defect: {out}");
    assert!(out.contains("checks/duplicate_titles.rs"), "the message must name the missing file: {out}");
    assert!(!out.contains("DEF-001"), "the defect that closes properly must not be flagged: {out}");
}

#[test]
fn test_STR_010_repository_defects_close_with_checks() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (code, out) = se(&repo, &["check"]);
    assert_eq!(code, 0, "DEF-001 and DEF-002 in this repository close with checks: {out}");
}
