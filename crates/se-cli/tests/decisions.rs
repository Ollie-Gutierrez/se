//! Design decisions from alternatives (STR-026).
//!
//! A DEC without a class must carry at least two different candidates,
//! criteria, owner-approved weights (`approved:` whose first word is
//! exactly `yes`) and a `chosen:` option that is one of the candidates,
//! else `se check` rejects it with `incomplete-decision` at the DEC
//! heading line. TBD/TBR placeholders count as missing. A DEC with
//! `class: policy` or `class: scope` is exempt, but must give its
//! reason in `derivation:`.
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

fn check_with(name: &str, record: &str) -> (i32, String) {
    let root = project(name);
    std::fs::write(root.join("se/decisions.md"), format!("# Decisions\n\n{record}")).unwrap();
    let out = se(&root, &["check"]);
    let _ = std::fs::remove_dir_all(&root);
    out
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

const APPROVED_YESTERDAY: &str = "## DEC-110 Storage format
source: STK-001
candidates: A, flat files; B, embedded database
criteria: build cost, diffability
approved: yesterday: the owner approved the weights yesterday
chosen: A

The approval line holds a date, not the owner's yes.
";

const APPROVED_YESMAN: &str = "## DEC-111 Storage format
source: STK-001
candidates: A, flat files; B, embedded database
criteria: build cost, diffability
approved: yesman: the owner is still to approve the weights
chosen: A

The first word merely starts with `yes`.
";

const APPROVED_UPPER: &str = "## DEC-112 Storage format
source: STK-001
candidates: A, flat files; B, embedded database
criteria: build cost, diffability
approved: YES: owner approved the weights
chosen: A

The weights carry the owner's yes, spelled in upper case.
";

const REPEATED_CANDIDATES: &str = "## DEC-113 Storage format
source: STK-001
candidates: A, flat files; A, flat files
criteria: build cost, diffability
approved: yes: owner approved the weights
chosen: A

One alternative is listed twice.
";

const CHOSEN_NOT_CANDIDATE: &str = "## DEC-114 Storage format
source: STK-001
candidates: A, flat files; B, embedded database
criteria: build cost, diffability
approved: yes: owner approved the weights
chosen: C

The choice names an option that was never traded.
";

const PLACEHOLDER_CANDIDATES: &str = "## DEC-115 Storage format
source: STK-001
candidates: TBD; TBR
criteria: build cost, diffability
approved: yes: owner approved the weights
chosen: A

The alternatives are still to be decided.
";

const PLACEHOLDER_CRITERIA: &str = "## DEC-116 Storage format
source: STK-001
candidates: A, flat files; B, embedded database
criteria: TBD
approved: yes: owner approved the weights
chosen: A

The criteria are still to be decided.
";

const PLACEHOLDER_CHOSEN: &str = "## DEC-117 Storage format
source: STK-001
candidates: A, flat files; B, embedded database
criteria: build cost, diffability
approved: yes: owner approved the weights
chosen: TBR

The choice is still to be made.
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

/// The owner's approval is the word `yes`, and only that word: `yesterday`
/// and `yesman` are not approvals, while `YES` in any case is.
#[test]
fn test_STR_026_approved_must_be_exactly_yes() {
    let (code, out) = check_with("yesterday", APPROVED_YESTERDAY);
    assert_ne!(code, 0, "`approved: yesterday` must not count as the owner's yes: {out}");
    assert!(out.contains("DEC-110"), "{out}");
    assert!(out.contains("incomplete-decision"), "{out}");

    let (code, out) = check_with("yesman", APPROVED_YESMAN);
    assert_ne!(code, 0, "`approved: yesman` must not count as the owner's yes: {out}");
    assert!(out.contains("DEC-111"), "{out}");
    assert!(out.contains("incomplete-decision"), "{out}");

    let (code, out) = check_with("upper", APPROVED_UPPER);
    assert_eq!(code, 0, "`approved: YES` must count as the owner's yes: {out}");
}

/// A trade needs two different alternatives; one listed twice is one.
#[test]
fn test_STR_026_repeated_candidates_rejected() {
    let (code, out) = check_with("repeat", REPEATED_CANDIDATES);
    assert_ne!(code, 0, "candidates that repeat are one alternative, not two: {out}");
    assert!(out.contains("DEC-113"), "{out}");
    assert!(out.contains("incomplete-decision"), "{out}");
    assert!(out.contains("decisions.md:3:"), "must be reported at the DEC heading line: {out}");
}

/// The chosen option must be one of the candidates.
#[test]
fn test_STR_026_chosen_must_be_a_candidate() {
    let (code, out) = check_with("notcand", CHOSEN_NOT_CANDIDATE);
    assert_ne!(code, 0, "a chosen option that is not a candidate must be rejected: {out}");
    assert!(out.contains("DEC-114"), "{out}");
    assert!(out.contains("incomplete-decision"), "{out}");
    assert!(out.contains("decisions.md:3:"), "must be reported at the DEC heading line: {out}");
}

/// TBD/TBR placeholders hold no alternatives, criteria or choice.
#[test]
fn test_STR_026_placeholder_trade_attributes_rejected() {
    let cases = [
        ("cand", PLACEHOLDER_CANDIDATES, "DEC-115"),
        ("crit", PLACEHOLDER_CRITERIA, "DEC-116"),
        ("chosen", PLACEHOLDER_CHOSEN, "DEC-117"),
    ];
    for (name, record, id) in cases {
        let (code, out) = check_with(name, record);
        assert_ne!(code, 0, "a TBD/TBR trade attribute must be rejected: {out}");
        assert!(out.contains(id), "{out}");
        assert!(out.contains("incomplete-decision"), "{out}");
        assert!(out.contains("decisions.md:3:"), "must be reported at the DEC heading line: {out}");
    }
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
    // The DEC-004 record stops at the next heading, so a later DEC cannot
    // satisfy its own checks.
    let start = text.find("## DEC-004 ").unwrap();
    let rest = &text[start..];
    let end = rest[3..].find("\n## ").map_or(rest.len(), |i| i + 3);
    let dec4 = &rest[..end];
    for key in ["candidates:", "criteria:", "approved:", "chosen:"] {
        assert!(dec4.contains(key), "DEC-004 lacks {key}");
    }
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "{out}");
}
