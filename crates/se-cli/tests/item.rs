//! `se item` writes against a scratch copy of the basic fixture.

use std::path::{Path, PathBuf};
use std::process::Command;

fn scratch(name: &str) -> PathBuf {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/projects/basic");
    let dst = std::env::temp_dir().join(format!("se-item-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dst);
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

fn se(root: &Path, args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_se"))
        .args(args)
        .current_dir(root)
        .env_remove("SE_ROOT")
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

const FULL_SYR: &[&str] = &[
    "item",
    "add",
    "SYR",
    "--title",
    "Export format",
    "--set",
    "from=STR-001",
    "--set",
    "derivation=Fixes the file format the requirement leaves open.",
    "--set",
    "rationale=Interchange.",
    "--set",
    "class=functional",
    "--set",
    "verify=T",
    "--set",
    "criteria=Output validates against the schema.",
    "--body",
    "The exporter shall write the export in the documented format.",
];

#[test]
fn rejected_add_writes_nothing() {
    let root = scratch("reject");
    let before = std::fs::read_to_string(root.join("se/requirements.md")).unwrap();
    let (code, out) = se(
        &root,
        &[
            "item",
            "add",
            "SYR",
            "--title",
            "Bare",
            "--set",
            "from=STR-001",
        ],
    );
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("rejected, nothing written") && out.contains("no `derivation:`"),
        "{out}"
    );
    assert_eq!(
        std::fs::read_to_string(root.join("se/requirements.md")).unwrap(),
        before
    );
}

#[test]
fn lint_errors_reject_edits() {
    let root = scratch("lint");
    let (code, out) = se(&root, &["item", "update", "STR-001", "--body", "The system shall export quickly, where possible."]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("[R35]") && out.contains("[R8]"), "{out}");
}

#[test]
fn add_update_retire_roundtrip() {
    let root = scratch("roundtrip");
    let (code, out) = se(&root, FULL_SYR);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.starts_with("SYR-002 written to se/requirements.md"),
        "{out}"
    );
    assert_eq!(se(&root, &["check"]).0, 0);

    let (code, out) = se(&root, &["item", "update", "SYR-002", "--set", "verify=X"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("`verify: X` is not valid"));

    let (code, _) = se(
        &root,
        &["item", "update", "SYR-002", "--set", "retired=sneaky"],
    );
    assert_eq!(code, 2);

    assert_eq!(
        se(&root, &["check", "--strict"]).0,
        1,
        "NEED-002 is underived"
    );
    let (code, out) = se(
        &root,
        &[
            "item",
            "retire",
            "NEED-002",
            "--reason",
            "Out of scope for v1.",
        ],
    );
    assert_eq!(code, 0, "{out}");
    assert_eq!(se(&root, &["check", "--strict"]).0, 0);
    assert_eq!(
        se(&root, &["fmt", "--check"]).0,
        0,
        "edits leave files canonical"
    );
}

#[test]
fn add_to_child_node_creates_file() {
    let root = scratch("node");
    let (code, out) = se(
        &root,
        &[
            "item",
            "add",
            "STK",
            "--node",
            "engine",
            "--title",
            "Parent node",
            "--set",
            "interest=high",
            "--set",
            "influence=high",
        ],
    );
    assert_eq!(code, 0, "{out}");
    let text = std::fs::read_to_string(root.join("se/nodes/engine/stakeholders.md")).unwrap();
    assert_eq!(
        text,
        "# Stakeholders\n\n## STK-002 Parent node\ninterest: high\ninfluence: high\n"
    );
    assert!(se(&root, &["status"]).1.contains("engine: STK 1"));
}

#[test]
fn cost_add_shows_in_status() {
    let root = scratch("cost");
    let (code, _) = se(
        &root,
        &[
            "cost", "add", "--role", "reviewer", "--stage", "sfr", "--input", "500", "--usd", "0.1",
        ],
    );
    assert_eq!(code, 0);
    assert!(
        se(&root, &["status"])
            .1
            .contains("cost reviewer: 1 session(s), 500 in")
    );
}
