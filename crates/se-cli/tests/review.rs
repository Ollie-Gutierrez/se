//! Reviews and owner sign-off at planned gates (STR-027, STR-028).
#![allow(non_snake_case)]

use std::path::Path;
use std::process::Command;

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

fn root(_name: &str, plan: &str) -> common::TempProject {
    let dir = common::TempProject::new();
    std::fs::create_dir_all(dir.join("se/reviews")).unwrap();
    std::fs::write(dir.join("se/project-plan.md"), plan).unwrap();
    dir
}

fn se(root: &Path, args: &[&str]) -> (i32, String) {
    let out =
        Command::new(env!("CARGO_BIN_EXE_se")).args(args).current_dir(root).env_remove("SE_ROOT").output().unwrap();
    (
        out.status.code().unwrap(),
        format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)),
    )
}

const PLAN: &str = "# SEMP\n\n## Gates\n\n| Gate | Owner sign-off |\n|---|---|\n| SRR | no |\n| PDR | yes |\n";

fn write(r: &Path, name: &str, body: &str) {
    std::fs::write(r.join("se/reviews").join(name), body).unwrap();
}

#[test]
fn test_STR_027_gate_without_review_record_fails() {
    let r = root("027a", PLAN);
    let (code, out) = se(&r, &["review", "check", "SRR"]);
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("SRR") && out.to_lowercase().contains("review"), "{out}");
}

#[test]
fn test_STR_027_gate_with_review_record_passes() {
    let r = root("027b", PLAN);
    write(&r, "srr-1.md", "# Review SRR 1\n");
    let (code, out) = se(&r, &["review", "check", "SRR"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn test_STR_027_unplanned_gate_name_rejected() {
    let r = root("027c", PLAN);
    let (code, out) = se(&r, &["review", "check", "NOPE"]);
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("NOPE"), "{out}");
}

#[test]
fn test_STR_028_owner_gate_without_signoff_fails() {
    let r = root("028a", PLAN);
    write(&r, "pdr-1.md", "# Review PDR 1\n");
    let (code, out) = se(&r, &["review", "check", "PDR"]);
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("PDR") && out.to_lowercase().contains("sign"), "{out}");
}

#[test]
fn test_STR_028_owner_gate_with_signoff_passes() {
    let r = root("028b", PLAN);
    write(&r, "pdr-1.md", "# Review PDR 1\n\nPDR 1 signed by STK-001\n");
    let (code, out) = se(&r, &["review", "check", "PDR"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn test_STR_028_newest_record_must_be_signed() {
    let r = root("028c", PLAN);
    write(&r, "pdr-1.md", "PDR 1 signed by STK-001\n");
    write(&r, "pdr-2.md", "# Review PDR 2\n");
    let (code, out) = se(&r, &["review", "check", "PDR"]);
    assert_ne!(code, 0, "{out}");
}

#[test]
fn test_STR_028_repository_pdr_gate() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (code, out) = se(&repo, &["review", "check", "PDR"]);
    assert_eq!(code, 0, "{out}");
}
