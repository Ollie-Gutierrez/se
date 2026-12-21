#![allow(non_snake_case)]
//! Golden tests: run commands against fixture projects and compare stdout and
//! exit code with `tests/fixtures/projects/<name>/expected/<case>.txt`.
//! Regenerate with `UPDATE_GOLDEN=1 cargo test`, then review the diff.

use std::path::{Path, PathBuf};
use std::process::Command;

const CASES: &[(&str, &str, &[&str])] = &[
    ("basic", "check", &["check"]),
    ("basic", "check-strict", &["check", "--strict"]),
    ("basic", "status", &["status"]),
    ("basic", "trace", &["trace"]),
    ("basic", "impact-str", &["impact", "STR-001"]),
    ("basic", "fmt-check", &["fmt", "--check"]),
    ("broken", "check", &["check"]),
    ("broken", "check-json", &["check", "--json"]),
    ("broken", "lint", &["lint"]),
    ("basic", "lint", &["lint"]),
    ("broken", "impact-missing", &["impact", "SYR-404"]),
];

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/projects")
}

fn se(root: &Path, args: &[&str]) -> (i32, String) {
    let out =
        Command::new(env!("CARGO_BIN_EXE_se")).args(args).current_dir(root).env_remove("SE_ROOT").output().unwrap();
    (
        out.status.code().unwrap(),
        format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)),
    )
}

mod common;

fn scratch(_name: &str) -> common::TempProject {
    let src = fixtures().join("basic");
    let dst = common::TempProject::new();
    copy(&src, &dst);
    dst
}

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

#[test]
fn test_SYR_017_golden_outputs() {
    let update = std::env::var_os("UPDATE_GOLDEN").is_some();
    let mut failures = Vec::new();
    for (project, case, args) in CASES {
        let dir = fixtures().join(project);
        let out = Command::new(env!("CARGO_BIN_EXE_se"))
            .args(*args)
            .current_dir(&dir)
            .env_remove("SE_ROOT")
            .output()
            .unwrap();
        let actual = format!(
            "exit: {}\n{}{}",
            out.status.code().unwrap(),
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let path = fixtures().join("../expected").join(project).join(format!("{case}.txt"));
        if update {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, &actual).unwrap();
            continue;
        }
        let expected = std::fs::read_to_string(&path).unwrap_or_default();
        if expected != actual {
            failures.push(format!("{project}/{case}:\n--- expected\n{expected}--- actual\n{actual}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

// The golden case names above credit only the IDs written with a prefix, so
// each requirement the outputs cover also gets its own test, named
// `test_SYR_0nn_...`, that asserts its criteria directly.

/// SYR-006: a statement breaking a writing rule is reported with rule and fix.
#[test]
fn test_SYR_006_writing_rule_reported() {
    let (code, out) = se(&fixtures().join("broken"), &["lint"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("error[R18] no \"shall\" in STR-001 statement: state exactly one obligation"), "{out}");
}

/// SYR-007: a plan-listed solution term is reported.
#[test]
fn test_SYR_007_solution_term_reported() {
    let (code, out) = se(&fixtures().join("broken"), &["lint"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("error[R31] solution term 'database' in NEED-001"), "{out}");
}

/// SYR-008: an item with `from:` and no derivation is reported.
#[test]
fn test_SYR_008_require_derivation() {
    let root = scratch("derivation");
    let f = root.join("se/requirements.md");
    let mut s = std::fs::read_to_string(&f).unwrap();
    s.push_str(
        "\n## SYR-099 No reason\nfrom: STR-001\nclass: functional\nverify: T\ncriteria: c\n\nThe system shall do x.\n",
    );
    std::fs::write(&f, s).unwrap();
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("SYR-099 has `from:` but no `derivation:`"), "{out}");
}

/// SYR-009: the tests naming a requirement are listed from the requirement.
#[test]
fn test_SYR_009_link_tests_to_requirements() {
    let (code, out) = se(&fixtures().join("basic"), &["impact", "SYR-001"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("tests/export.rs:2 [SYR-001] fn test_SYR_001_export_time()"),
        "the test naming SYR-001 is listed: {out}"
    );
    assert!(!out.contains("test_SYR_0010_unrelated"), "a longer ID does not name the requirement: {out}");
}

/// SYR-012: the listing for a changed item holds each derived item, each
/// citing record, and each test and code line naming the item.
#[test]
fn test_SYR_012_list_impact() {
    let (code, out) = se(&fixtures().join("basic"), &["impact", "STR-001"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("derived: FN-001, SYR-001, EL-001"), "each derived item: {out}");
    assert!(out.contains("records: DEF-001, TSK-001, TSK-002"), "each citing record: {out}");
    assert!(
        out.contains("tests/export.rs:2 [SYR-001] fn test_SYR_001_export_time()"),
        "each test and code line naming the item: {out}"
    );
}

/// SYR-013: a need not derived into requirements is reported as a gap.
#[test]
fn test_SYR_013_trace_and_report_gaps() {
    let (code, out) = se(&fixtures().join("basic"), &["check", "--strict"]);
    assert_eq!(code, 1, "the gap fails the strict check: {out}");
    assert!(
        out.contains("gap[underived] NEED-002 is not derived into any STR yet"),
        "the underived need is reported as a gap: {out}"
    );
}

/// SYR-014: a need missing a part is rejected and the message names the part.
#[test]
fn test_SYR_014_record_complete_needs() {
    let root = scratch("need");
    let before = std::fs::read_to_string(root.join("se/needs.md")).unwrap();
    let (code, out) = se(
        &root,
        &[
            "item",
            "add",
            "NEED",
            "--title",
            "Print the project",
            "--body",
            "The stakeholders need the system to print the project.",
        ],
    );
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("rejected, nothing written"), "{out}");
    for part in ["source", "rationale", "priority", "validate"] {
        assert!(out.contains(&format!("needs `{part}:`")), "the message names `{part}`: {out}");
    }
    assert_eq!(std::fs::read_to_string(root.join("se/needs.md")).unwrap(), before);
}
