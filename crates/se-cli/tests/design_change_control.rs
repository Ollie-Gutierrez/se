//! Change control on baselined design items (STR-019, TSK-026, CDR 1 Q4).
//!
//! A DR, EL or DEC item whose content changed since the latest baseline tag,
//! with no approved CHG or DEF citing it, is reported by `se check` exactly
//! as a changed STR is — each item's own finding line carries both its ID
//! and the changed-after-the-baseline wording — and an approved CHG citing
//! the item clears it. Each
//! fixture project carries the basic project plus one DR and one DEC, all
//! committed and tagged as the baseline before anything is edited. The DR
//! and EL edits sit in the combined tests so the whole set fails until every
//! one of the three item types is controlled.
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

fn sh(root: &Path, cmd: &str) {
    let ok = Command::new("sh").arg("-c").arg(cmd).current_dir(root).status().unwrap();
    assert!(ok.success(), "{cmd}");
}

/// Scratch git project with TSK-001 done, one DR in `se/design.md` and one
/// DEC in `se/decisions.md`, committed and tagged as a baseline.
fn baselined(_name: &str) -> common::TempProject {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/projects/basic");
    let dst = common::TempProject::new();
    copy(&src, &dst);
    let tasks = dst.join("se/tasks.md");
    let t = std::fs::read_to_string(&tasks).unwrap().replacen("status: todo", "status: done", 1);
    std::fs::write(&tasks, t).unwrap();
    let design = dst.join("se/design.md");
    let d = std::fs::read_to_string(&design).unwrap();
    std::fs::write(
        &design,
        format!(
            "{d}\n## DR-001 Export buffers\nfrom: SYR-001\nderivation: Bounds the memory an export may \
             hold.\nrationale: Large exports must not exhaust memory.\nclass: constraint\nverify: T\n\
             criteria: An export of a 10 MB project holds at most 10 MB in memory.\n\nThe exporter shall \
             stream the export file.\n"
        ),
    )
    .unwrap();
    std::fs::write(
        dst.join("se/decisions.md"),
        "# Decisions\n\n## DEC-001 Export buffering strategy\nsource: STK-001\ncandidates: A, stream the \
         export; B, build it in memory\ncriteria: memory use, code cost\napproved: yes: owner approved the \
         weights\nchosen: A\n\nStreaming keeps memory flat for any project size.\n",
    )
    .unwrap();
    sh(
        &dst,
        "git init -q && git config user.name t && git config user.email t@t && git add -A && git commit -qm base && git tag se/root/base",
    );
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

/// Whether one line of `out` is the item's own change-control finding: the
/// line carries both the item's ID and the changed-after-the-baseline
/// wording, not one of them here and the other on another item's line.
fn own_finding(out: &str, id: &str) -> bool {
    out.lines().any(|l| l.contains(id) && l.contains("changed after the baseline"))
}

/// The contributor rewords DR-001, a baselined design requirement.
fn edit_dr(root: &Path) {
    let p = root.join("se/design.md");
    let s = std::fs::read_to_string(&p).unwrap();
    std::fs::write(&p, format!("{s}\nChanged after the baseline.\n")).unwrap();
}

/// The contributor rewords EL-001, a baselined element.
fn edit_el(root: &Path) {
    const WAS: &str = "derivation: Allocated the export function and its timing.";
    let p = root.join("se/design.md");
    let s = std::fs::read_to_string(&p).unwrap();
    assert!(s.contains(WAS), "EL-001 derivation not found in the fixture");
    std::fs::write(&p, s.replacen(WAS, "derivation: Allocated the export function, its timing and buffering.", 1))
        .unwrap();
}

/// The contributor rewords DEC-001, a baselined decision.
fn edit_dec(root: &Path) {
    let p = root.join("se/decisions.md");
    let s = std::fs::read_to_string(&p).unwrap();
    std::fs::write(&p, format!("{s}\nChanged after the baseline.\n")).unwrap();
}

/// Appends an approved CHG for each changed design item, citing the item.
fn add_chgs(root: &Path) {
    let p = root.join("se/changes.md");
    let s = std::fs::read_to_string(&p).unwrap();
    std::fs::write(
        &p,
        format!(
            "{s}\n## CHG-001 Reword the export buffers rule\nfrom: DR-001\napproved: yes: the owner approved \
             the change\n\nChange DR-001 to record the flush.\n\n## CHG-002 Extend the exporter \
             allocation\nfrom: EL-001\napproved: yes: the owner approved the change\n\nChange EL-001 to \
             cover buffering.\n\n## CHG-003 Reword the buffering decision\nfrom: DEC-001\napproved: yes: the \
             owner approved the change\n\nChange DEC-001 to record the stream flush.\n"
        ),
    )
    .unwrap();
}

/// An uncited edit to a baselined decision, on its own, is reported naming
/// the item exactly as a changed STR is.
#[test]
fn test_STR_019_uncited_DEC_edit_is_reported() {
    let root = baselined("dec");
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "the unchanged baseline must pass: {out}");
    edit_dec(&root);
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "an uncited change to a baselined decision must fail the check: {out}");
    assert!(out.contains("DEC-001"), "the finding must name the changed decision: {out}");
    assert!(out.contains("changed after the baseline"), "the report must read like a changed STR: {out}");
}

/// An uncited DR, EL or DEC edit is each reported naming the item, exactly
/// as a changed STR is: each item's own finding line carries both its ID and
/// the changed-after-the-baseline wording.
#[test]
fn test_STR_019_uncited_design_edits_are_each_reported() {
    let root = baselined("reported");
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "the unchanged baseline must pass: {out}");
    edit_dr(&root);
    edit_el(&root);
    edit_dec(&root);
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "uncited changes to baselined design items must fail the check: {out}");
    assert!(own_finding(&out, "DR-001"), "DR-001's own finding line must carry its ID and the change wording: {out}");
    assert!(own_finding(&out, "EL-001"), "EL-001's own finding line must carry its ID and the change wording: {out}");
    assert!(own_finding(&out, "DEC-001"), "DEC-001's own finding line must carry its ID and the change wording: {out}");
}

/// Each changed design item is cleared by an approved CHG citing it, and
/// this repository still checks clean under the same control.
#[test]
fn test_STR_019_approved_chg_clears_design_edits_and_repo_stays_clean() {
    let root = baselined("cleared");
    edit_dr(&root);
    edit_el(&root);
    edit_dec(&root);
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "uncited changes to baselined design items must fail the check: {out}");
    assert!(
        own_finding(&out, "DR-001"),
        "the uncited design rule must be reported on its own line before it is cleared: {out}"
    );
    assert!(
        own_finding(&out, "EL-001"),
        "the uncited element must be reported on its own line before it is cleared: {out}"
    );
    assert!(
        own_finding(&out, "DEC-001"),
        "the uncited decision must be reported on its own line before it is cleared: {out}"
    );
    add_chgs(&root);
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "an approved CHG citing each item clears the change: {out}");
    assert!(!out.contains("changed after the baseline"), "{out}");
    // The same control must leave se's own repository clean.
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (code, out) = se(&repo, &["check"]);
    assert_eq!(code, 0, "this repository must still check clean: {out}");
}
