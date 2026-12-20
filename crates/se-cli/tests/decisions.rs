//! Design decisions from alternatives (STR-026).
//!
//! A DEC without a class must carry at least two candidates, criteria,
//! owner-approved weights (`approved:`) and a `chosen:` option, else
//! `se check` rejects it. A DEC with `class: policy` or `class: scope`
//! is exempt, but must give its reason in `derivation:`.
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

fn project(name: &str) -> PathBuf {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/projects/basic");
    let dst = std::env::temp_dir().join(format!("se-str026-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dst);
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

fn check_with(name: &str, record: &str) -> (i32, String) {
    let root = project(name);
    std::fs::write(root.join("se/decisions.md"), format!("# Decisions\n\n{record}")).unwrap();
    se(&root, &["check"])
}

const FULL: &str = "## DEC-101 Storage format
source: STK-001
candidates: A, flat files; B, embedded database
criteria: build cost, diffability
approved: yes: owner approved the weights
chosen: A

Flat files win on diffability.
";

const NO_CANDIDATES: &str = "## DEC-102 Storage format
source: STK-001
criteria: build cost, diffability
approved: yes: owner approved the weights
chosen: A

Body.
";

const ONE_CANDIDATE: &str = "## DEC-103 Storage format
source: STK-001
candidates: A, flat files
criteria: build cost, diffability
approved: yes: owner approved the weights
chosen: A

Body.
";

const NO_CRITERIA: &str = "## DEC-104 Storage format
source: STK-001
candidates: A, flat files; B, embedded database
approved: yes: owner approved the weights
chosen: A

Body.
";

const NO_APPROVAL: &str = "## DEC-105 Storage format
source: STK-001
candidates: A, flat files; B, embedded database
criteria: build cost, diffability
chosen: A

Body.
";

const NO_CHOSEN: &str = "## DEC-106 Storage format
source: STK-001
candidates: A, flat files; B, embedded database
criteria: build cost, diffability
approved: yes: owner approved the weights

Body.
";

const POLICY: &str = "## DEC-107 Prefer reuse
source: STK-001
class: policy
derivation: A standing rule of the owner, not a trade between options.

Body.
";

const SCOPE: &str = "## DEC-108 Leave out corpus tooling
source: STK-001
class: scope
derivation: A scoping choice recorded by the owner; nothing was traded.

Body.
";

const POLICY_NO_REASON: &str = "## DEC-109 Prefer reuse
source: STK-001
class: policy

No reason given.
";

#[test]
fn test_STR_026_complete_decision_passes() {
    let (code, out) = check_with("full", FULL);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn test_STR_026_missing_candidates_rejected() {
    let (code, out) = check_with("nocand", NO_CANDIDATES);
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("DEC-102"), "{out}");
}

#[test]
fn test_STR_026_single_candidate_rejected() {
    let (code, out) = check_with("onecand", ONE_CANDIDATE);
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("DEC-103"), "{out}");
}

#[test]
fn test_STR_026_missing_criteria_rejected() {
    let (code, out) = check_with("nocrit", NO_CRITERIA);
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("DEC-104"), "{out}");
}

#[test]
fn test_STR_026_missing_owner_approval_rejected() {
    let (code, out) = check_with("noappr", NO_APPROVAL);
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("DEC-105"), "{out}");
}

#[test]
fn test_STR_026_missing_chosen_rejected() {
    let (code, out) = check_with("nochosen", NO_CHOSEN);
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("DEC-106"), "{out}");
}

#[test]
fn test_STR_026_policy_and_scope_classes_exempt() {
    let (code, out) = check_with("classes", &format!("{POLICY}\n{SCOPE}"));
    assert_eq!(code, 0, "{out}");
}

#[test]
fn test_STR_026_class_without_reason_rejected() {
    let (code, out) = check_with("noreason", POLICY_NO_REASON);
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("DEC-109"), "{out}");
}

#[test]
fn test_STR_026_this_repository_checks_clean_and_classes_recorded() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let text = std::fs::read_to_string(root.join("se/decisions.md")).unwrap();
    for id in ["DEC-001", "DEC-002", "DEC-003", "DEC-005"] {
        let start = text.find(&format!("## {id} ")).unwrap();
        let rest = &text[start..];
        let end = rest[3..].find("\n## ").map_or(rest.len(), |i| i + 3);
        let rec = &rest[..end];
        assert!(rec.contains("class: policy") || rec.contains("class: scope"), "{id} lacks a class");
        assert!(rec.contains("derivation:"), "{id} lacks a derivation");
    }
    let dec4 = &text[text.find("## DEC-004 ").unwrap()..];
    for key in ["candidates:", "criteria:", "approved:", "chosen:"] {
        assert!(dec4.contains(key), "DEC-004 lacks {key}");
    }
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "{out}");
}
