//! External changes through the same checks (STR-040).
//!
//! A change made outside se — a commit from a contributor who never runs se —
//! is judged by the same gate, checks and review as a task: rejected while no
//! approved change record cites each changed baselined item, or while a check
//! or the gate fails, and accepted only when the record is approved and the
//! gate is green. A commit since the baseline that changes product or test
//! paths and carries no `TSK-` task subject — the contributor's commit — is
//! an external change, and it is also rejected while `se/reviews/ledger.jsonl`
//! holds no review for it under the key `EXT:<commit>`, or while that review's
//! latest verdict is fail. Each fixture is a git project baselined at the tag
//! `se/root/base`; the contributor commits directly, never through a se
//! session.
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

/// The commit currently checked out: the commit an external-change finding
/// must name.
fn head(root: &Path) -> String {
    let out = Command::new("git").arg("rev-parse").arg("HEAD").current_dir(root).output().unwrap();
    assert!(out.status.success(), "git rev-parse HEAD");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// The `EXT:<commit>` keys a review of `commit` is recorded under. The key is
/// the commit with the `EXT:` prefix; the spec fixes prefix and commit, not
/// the id's length, so the review is recorded under the full id and the short
/// forms git and se print, and any one of them covers the change.
fn ext_keys(commit: &str) -> Vec<String> {
    [commit.to_owned(), commit[..10].to_owned(), commit[..7].to_owned()]
        .into_iter()
        .map(|c| format!("EXT:{c}"))
        .collect()
}

/// Record review verdicts for `commit` in `se/reviews/ledger.jsonl`, one line
/// per verdict per key form, in order: the latest verdict for a key decides.
fn review(root: &Path, commit: &str, verdicts: &[&str]) {
    let p = root.join("se/reviews/ledger.jsonl");
    let mut s = std::fs::read_to_string(&p).unwrap_or_default();
    for v in verdicts {
        for k in ext_keys(commit) {
            s.push_str(&format!("{{\"key\":\"{k}\",\"verdict\":\"{v}\"}}\n"));
        }
    }
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, s).unwrap();
}

/// The contributor changes product code, the path the product is built from.
fn edit_src(root: &Path) {
    let p = root.join("src/export.rs");
    let s = std::fs::read_to_string(&p).unwrap();
    std::fs::write(&p, format!("{s}\npub fn export_fast() {{}}\n")).unwrap();
}

/// The contributor also changes a test.
fn edit_test(root: &Path) {
    let p = root.join("tests/export.rs");
    let s = std::fs::read_to_string(&p).unwrap();
    std::fs::write(&p, format!("{s}\n#[test]\nfn test_SYR_001_export_time_faster() {{}}\n")).unwrap();
}

/// An external change with no review is reported: a commit since the baseline
/// that changes product or test paths and carries no `TSK-` task subject has
/// no entry in `se/reviews/ledger.jsonl`, so `se check` names the commit and
/// documents the `EXT:<commit>` key its review goes under, and `se gate` fails
/// with it.
#[test]
fn test_STR_040_external_change_without_review_is_reported() {
    let root = baselined("unreviewed");
    edit_src(&root);
    edit_test(&root);
    outside(&root, "pr: speed up the export path");
    let commit = head(&root);
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "an external change no review covers must fail se check: {out}");
    assert!(out.contains(&commit[..7]), "the finding must name the commit: {out}");
    assert!(out.contains("EXT:"), "the finding must document the EXT:<commit> ledger key: {out}");
    assert!(out.to_lowercase().contains("review"), "the finding must say the change needs a review: {out}");
    let (code, out) = se(&root, &["gate", "fast"]);
    assert_ne!(code, 0, "an external change no review covers must fail se gate: {out}");
}

/// An external change whose latest review verdict is fail stays reported; a
/// later passing verdict of the same change clears it, because the latest
/// verdict for the commit decides.
#[test]
fn test_STR_040_external_change_with_failing_review_is_reported() {
    let root = baselined("failed-review");
    edit_src(&root);
    outside(&root, "pr: speed up the export path");
    let commit = head(&root);
    review(&root, &commit, &["fail"]);
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "an external change whose review failed must fail se check: {out}");
    assert!(out.contains(&commit[..7]), "the finding must name the commit: {out}");
    assert!(out.contains("EXT:"), "the finding must document the EXT:<commit> ledger key: {out}");

    // Counter-check: the same change is reviewed again and passes, and the
    // latest verdict clears the earlier fail.
    review(&root, &commit, &["pass"]);
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "the latest verdict decides, and it passes: {out}");
}

/// A passing review — pass or pass-with-actions — clears an external change,
/// which then goes through the same check and gate as a task's change.
#[test]
fn test_STR_040_external_change_with_passing_review_is_clean() {
    let root = baselined("passed-review");
    edit_src(&root);
    edit_test(&root);
    outside(&root, "pr: speed up the export path");
    let commit = head(&root);
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "before the review the external change is reported: {out}");
    review(&root, &commit, &["pass"]);
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "a passing review clears the external change: {out}");
    let (code, out) = se(&root, &["gate", "full"]);
    assert_eq!(code, 0, "a reviewed external change passes the gate: {out}");

    // A pass-with-actions verdict clears it too.
    let root = baselined("actions-review");
    edit_src(&root);
    outside(&root, "pr: tidy the export path");
    review(&root, &head(&root), &["pass-with-actions"]);
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "a pass-with-actions review clears the external change: {out}");
}

/// A task commit — the `TSK-` subject a finished `se run` session leaves — is
/// never an external change, however it changes product or test paths and
/// however the review ledger stands.
#[test]
fn test_STR_040_task_commit_is_not_external() {
    let root = baselined("task-commit");
    edit_src(&root);
    edit_test(&root);
    owner(&root, "feat(TSK-001): make the export path faster");
    let task = head(&root);
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "a task commit owes no external review: {out}");

    // Counter-check: the next commit changes the same paths without a task
    // subject, and only that one is reported.
    edit_src(&root);
    outside(&root, "pr: speed up the export path even more");
    let external = head(&root);
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "the commit without a task subject is an external change: {out}");
    assert!(out.contains(&external[..7]), "the finding must name the external commit: {out}");
    assert!(!out.contains(&task[..7]), "the task commit must not be reported: {out}");
}
