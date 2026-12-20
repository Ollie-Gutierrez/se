//! External changes through the same checks (STR-040).
//!
//! A change made outside se — a commit from a contributor who never runs se —
//! is judged by the same gate and checks as a task: rejected while no approved
//! change record cites each changed baselined item, or while a check or the
//! gate fails, and accepted only when the record is approved and the gate is
//! green. Each fixture is a git project baselined at the tag `se/root/base`;
//! the contributor commits directly, never through a se session.
#![allow(non_snake_case)]

use std::path::{Path, PathBuf};
use std::process::Command;

/// A gate script whose every mode passes.
const GATE: &str = "#!/bin/sh\ncase $1 in fast|test|full) exit 0 ;; *) exit 2 ;; esac\n";

/// A gate script whose every mode fails.
const BROKEN_GATE: &str = "#!/bin/sh\nexit 1\n";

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

fn sh(root: &Path, cmd: &str) {
    let ok = Command::new("sh").arg("-c").arg(cmd).current_dir(root).status().unwrap();
    assert!(ok.success(), "{cmd}");
}

fn se(root: &Path, args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_se"))
        .args(args)
        .current_dir(root)
        .env_remove("SE_ROOT")
        .env_remove("SE_CORPUS")
        .env("XDG_CONFIG_HOME", root.join("no-global-config"))
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)),
    )
}

/// Scratch git project with TSK-001 done, a passing gate script, committed and
/// tagged as a baseline.
fn baselined(name: &str) -> PathBuf {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/projects/basic");
    let dst = std::env::temp_dir().join(format!("se-str040-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dst);
    copy(&src, &dst);
    std::fs::write(dst.join("se/gate"), GATE).unwrap();
    let tasks = dst.join("se/tasks.md");
    let t = std::fs::read_to_string(&tasks).unwrap().replacen("status: todo", "status: done", 1);
    std::fs::write(&tasks, t).unwrap();
    sh(
        &dst,
        "chmod +x se/gate && git init -q && git config user.name owner && git config user.email owner@example.org && git add -A && git commit -qm baseline && git tag se/root/base",
    );
    dst
}

/// A commit made outside se: a contributor with no se session commits directly.
fn outside(root: &Path, msg: &str) {
    sh(root, &format!("git -c user.name=contributor -c user.email=contributor@example.org commit -aqm '{msg}'"));
}

/// A commit by the owner, e.g. recording an approval.
fn owner(root: &Path, msg: &str) {
    sh(root, &format!("git commit -aqm '{msg}'"));
}

/// The contributor rewords SYR-001, a baselined requirement.
fn edit_syr(root: &Path) {
    let p = root.join("se/requirements.md");
    let s = std::fs::read_to_string(&p).unwrap();
    std::fs::write(&p, format!("{s}\nChanged outside se.\n")).unwrap();
}

/// The contributor also rewords STR-001, another baselined requirement.
fn edit_str(root: &Path) {
    const WAS: &str = "the system shall write the project to one file.";
    let p = root.join("se/requirements.md");
    let s = std::fs::read_to_string(&p).unwrap();
    assert!(s.contains(WAS), "STR-001 statement not found in the fixture");
    std::fs::write(&p, s.replacen(WAS, "the system shall write the project to one file, flushing buffers.", 1))
        .unwrap();
}

/// CHG-001 citing SYR-001: `approved` adds the owner's sign-off, `file` also
/// names `se/requirements.md`, the file SYR-001 lives in.
fn chg(approved: bool, file: bool) -> String {
    let mut t = String::from("\n## CHG-001 Reword the export time statement\nfrom: SYR-001\n");
    if approved {
        t.push_str("approved: yes: owner approved the change\n");
    }
    t.push_str("\nChange SYR-001");
    if file {
        t.push_str(" in se/requirements.md");
    }
    t.push_str(" to reword the export time statement.\n");
    t
}

/// Append CHG-001 citing SYR-001 to `se/changes.md`.
fn add_chg(root: &Path, approved: bool, file: bool) {
    let p = root.join("se/changes.md");
    let s = std::fs::read_to_string(&p).unwrap();
    let c = chg(approved, file);
    std::fs::write(&p, format!("{s}{c}")).unwrap();
}

/// An external edit with no change record at all: both `se check` and `se gate`
/// reject it.
#[test]
fn test_STR_040_external_edit_without_chg_is_rejected() {
    let root = baselined("uncited");
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "the unchanged baseline must pass se check: {out}");
    let (code, out) = se(&root, &["gate", "fast"]);
    assert_eq!(code, 0, "the unchanged baseline must pass the gate: {out}");
    edit_syr(&root);
    outside(&root, "pr: reword the export time statement");
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "an external change no record cites must fail se check: {out}");
    assert!(out.contains("SYR-001"), "the finding must name the changed item: {out}");
    let (code, out) = se(&root, &["gate", "fast"]);
    assert_ne!(code, 0, "an external change no record cites must fail se gate: {out}");
}

/// An external edit passes only when an approved CHG cites it and the checks
/// and gate are green.
#[test]
fn test_STR_040_external_edit_with_citing_chg_and_passing_checks_is_accepted() {
    // A CHG the owner never approved does not authorise the change.
    let root = baselined("unapproved");
    edit_syr(&root);
    add_chg(&root, false, true);
    outside(&root, "pr: reword export, citing an unapproved change record");
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "an unapproved CHG must fail se check: {out}");
    let (code, out) = se(&root, &["gate", "fast"]);
    assert_ne!(code, 0, "an unapproved CHG must fail se gate: {out}");

    // Counter-check: the owner approves the record first, and the external
    // change then passes the same checks and gate as a task.
    let root = baselined("approved");
    add_chg(&root, true, true);
    owner(&root, "approve CHG-001");
    edit_syr(&root);
    outside(&root, "pr: reword the export time statement");
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "a cited, approved external change must pass se check: {out}");
    let (code, out) = se(&root, &["gate", "full"]);
    assert_eq!(code, 0, "a cited, approved external change must pass the gate: {out}");
}

/// An external edit is rejected while a check fails or while the gate fails.
#[test]
fn test_STR_040_external_edit_with_failing_gate_or_check_is_rejected() {
    // The CHG cites SYR-001 but not STR-001, changed by the same edit: each
    // changed baselined item must be cited, so check and gate reject.
    let root = baselined("partial");
    add_chg(&root, true, false);
    owner(&root, "approve CHG-001");
    edit_syr(&root);
    edit_str(&root);
    outside(&root, "pr: reword both export requirements");
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "an item the CHG does not cite must fail se check: {out}");
    assert!(out.contains("STR-001"), "the finding must name the uncited item: {out}");
    let (code, out) = se(&root, &["gate", "fast"]);
    assert_ne!(code, 0, "se gate must reject a change whose checks fail: {out}");

    // Counter-check: properly cited and approved, the change still cannot pass
    // while the gate itself fails.
    let root = baselined("brokengate");
    add_chg(&root, true, true);
    owner(&root, "approve CHG-001");
    edit_syr(&root);
    std::fs::write(root.join("se/gate"), BROKEN_GATE).unwrap();
    sh(&root, "chmod +x se/gate");
    outside(&root, "pr: reword export time and break the gate");
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "the change itself is cited and approved: {out}");
    let (code, out) = se(&root, &["gate", "fast"]);
    assert_ne!(code, 0, "an external change passes only through a green gate: {out}");
}
