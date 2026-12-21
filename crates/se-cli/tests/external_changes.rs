//! External changes through the same checks (STR-040).
//!
//! A change made outside se — a commit from a contributor who never runs se —
//! is judged by the same gate, checks and review as a task: rejected while no
//! approved change record cites each changed baselined item, or while a check
//! or the gate fails, and accepted only when the record is approved and the
//! gate is green. A commit since the baseline that changes product or test
//! paths and is not a task commit — a task commit is only the exact subject
//! `se run` writes, `feat(TSK-n): ...` or `test(TSK-n): ...` for a task in
//! `se/tasks.md`, not any subject `TSK-` merely appears in — the
//! contributor's commit — is an external change, and it is also rejected
//! while `se/reviews/ledger.jsonl` holds no review for it under the key
//! `EXT:<commit>`, or while that review's latest verdict is fail. The commits
//! since the baseline are found by walking history, the commits reachable
//! from HEAD and not from the baseline tag, not by reading the reflog, so a
//! fresh clone, whose reflog records no commits, and a fast-forward pull,
//! whose reflog lines start `pull:`, report the contributor's commit too.
//! A walk that cannot run cannot show there are no external commits, so a
//! walk that fails — HEAD on an unborn branch, so `git log se/root/base..HEAD`
//! errors — is a finding naming the baseline and git's error, never a silent
//! pass, and a commit whose changed paths git cannot read — a commit on a new
//! root, with no parent to diff against, or a commit whose diff git cannot
//! run, so `git::changed` itself fails — is reported with the
//! unreadable-paths message.
//! Each fixture is a git project baselined at the tag `se/root/base`; the
//! contributor commits directly, never through a se session.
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
fn baselined(_name: &str) -> common::TempProject {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/projects/basic");
    let dst = common::TempProject::new();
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

/// A fresh `git clone` of `src`: the same history and tags, but a reflog that
/// records no commit made in `src`, only the clone itself, so external
/// changes cannot be found by reading the reflog.
fn fresh_clone(src: &Path, _name: &str) -> common::TempProject {
    let dst = common::TempProject::new();
    let cmd = format!("git clone -q '{}' '{}'", src.display(), dst.display());
    sh(&dst, &cmd);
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

/// A fresh clone reports the contributor's commit. A clone carries the
/// history and the tags but no reflog for the commits made in the source
/// repository, so the commits since the baseline must be found by walking
/// history: `se check` names the unreviewed external commit the clone
/// checked out, `se gate` fails with it, and a review recorded in the clone
/// clears it, so the clone goes through the same checks as a task's change.
#[test]
fn test_STR_040_fresh_clone_reports_unreviewed_external_commit() {
    let src = baselined("clone-source");
    edit_src(&src);
    edit_test(&src);
    outside(&src, "pr: speed up the export path");
    let commit = head(&src);

    let root = fresh_clone(&src, "clone");
    assert_eq!(head(&root), commit, "the clone must check out the external commit");
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "an unreviewed external commit must fail se check in a clone: {out}");
    assert!(out.contains(&commit[..7]), "the finding must name the cloned commit: {out}");
    assert!(out.contains("EXT:"), "the finding must document the EXT:<commit> ledger key: {out}");
    let (code, out) = se(&root, &["gate", "fast"]);
    assert_ne!(code, 0, "an unreviewed external commit must fail se gate in a clone: {out}");

    // Counter-check: a review recorded in the clone clears it.
    review(&root, &commit, &["pass"]);
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "a reviewed external change must pass se check in the clone: {out}");
    let (code, out) = se(&root, &["gate", "full"]);
    assert_eq!(code, 0, "a reviewed external change must pass the gate in the clone: {out}");
}

/// A fast-forward pull reports the pulled commit. `git pull` moves HEAD with
/// a reflog line that starts `pull:`, not `commit:`, so the commits since the
/// baseline must again be found by walking history: after the clone pulls the
/// contributor's commit, `se check` names it, `se gate` fails with it, and a
/// review recorded after the pull clears it.
#[test]
fn test_STR_040_fast_forward_pull_reports_external_commit() {
    let origin = baselined("pull-origin");
    let root = fresh_clone(&origin, "pull");
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "the clone at the baseline must pass se check: {out}");

    // The contributor commits in origin; the clone pulls, fast-forwarding.
    edit_src(&origin);
    edit_test(&origin);
    outside(&origin, "pr: speed up the export path");
    let commit = head(&origin);
    sh(&root, "git -c pull.rebase=false pull -q");
    assert_eq!(head(&root), commit, "the pull must fast-forward to the external commit");

    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "an external commit pulled in a fast-forward must fail se check: {out}");
    assert!(out.contains(&commit[..7]), "the finding must name the pulled commit: {out}");
    assert!(out.contains("EXT:"), "the finding must document the EXT:<commit> ledger key: {out}");
    let (code, out) = se(&root, &["gate", "fast"]);
    assert_ne!(code, 0, "an external commit pulled in a fast-forward must fail se gate: {out}");

    // Counter-check: a review recorded after the pull clears it.
    review(&root, &commit, &["pass"]);
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "a reviewed pulled change must pass se check: {out}");
}

/// A subject that merely mentions a task id is still an external change.
/// Only the exact subject `se run` writes — `feat(TSK-n): ...` or
/// `test(TSK-n): ...` for a task in `se/tasks.md` — is a task commit; a
/// plain mention, a conventional-commit subject of another type, and a task
/// id that is no task in `se/tasks.md` all belong to the contributor and owe
/// a review, while the exact forms stay exempt.
#[test]
fn test_STR_040_subject_merely_mentioning_tsk_is_still_external() {
    // The subject mentions TSK-001, a task, but is not the form se run
    // writes: the commit is the contributor's and owes a review.
    let root = baselined("mention");
    edit_src(&root);
    outside(&root, "pr: tidy up after TSK-001 landed");
    let mention = head(&root);
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "a subject merely mentioning TSK-001 is still an external change: {out}");
    assert!(out.contains(&mention[..7]), "the finding must name the commit that mentions the task: {out}");
    assert!(out.contains("EXT:"), "the finding must document the EXT:<commit> ledger key: {out}");
    let (code, out) = se(&root, &["gate", "fast"]);
    assert_ne!(code, 0, "a subject merely mentioning TSK-001 must fail se gate: {out}");

    // A conventional-commit subject of the wrong type is equally external.
    let root = baselined("wrong-type");
    edit_src(&root);
    outside(&root, "fix(TSK-001): reword the export path");
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "only feat(TSK-n) and test(TSK-n) are the form se run writes: {out}");

    // A task id that is no task in se/tasks.md is equally external.
    let root = baselined("no-such-task");
    edit_src(&root);
    outside(&root, "feat(TSK-009): claim a task that does not exist");
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "a task id that is no task in se/tasks.md is still external: {out}");

    // Counter-check: the exact forms se run writes stay exempt, so the task
    // commits a session leaves owe no external review.
    let root = baselined("exact-feat");
    edit_src(&root);
    edit_test(&root);
    owner(&root, "feat(TSK-001): make the export path faster");
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "a feat(TSK-n) task commit stays exempt from the external review: {out}");

    let root = baselined("exact-test");
    edit_src(&root);
    edit_test(&root);
    owner(&root, "test(TSK-001): cover the export path");
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "a test(TSK-n) task commit stays exempt from the external review: {out}");
}

/// The branch HEAD is on, so a test that moves HEAD away can return to it.
fn git_branch(root: &Path) -> String {
    let out = Command::new("git").arg("symbolic-ref").arg("--short").arg("HEAD").current_dir(root).output().unwrap();
    assert!(out.status.success(), "git symbolic-ref HEAD");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// The error `git log <base>..HEAD` prints when the walk fails: what the
/// finding for a failed history walk must name.
fn git_log_error(root: &Path, base: &str) -> String {
    let out = Command::new("git").arg("log").arg(format!("{base}..HEAD")).current_dir(root).output().unwrap();
    let err = String::from_utf8_lossy(&out.stderr).trim().to_owned();
    assert!(!out.status.success(), "the fixture must make the history walk {base}..HEAD fail");
    assert!(!err.is_empty(), "git must say why the walk failed");
    err
}

/// Whether `out` names the git error `err`: the error in full, or any line of
/// it, since git may print more than one.
fn names_the_git_error(out: &str, err: &str) -> bool {
    out.contains(err) || err.lines().map(str::trim).any(|l| !l.is_empty() && out.contains(l))
}

/// A commit whose changed paths git cannot read is an external change all the
/// same, and `se check` fails with the unreadable-paths message instead of
/// claiming it changed product or test paths or passing silently. The fixture
/// keeps the baseline tag on the first root commit — a commit whose changed
/// paths git cannot list — and lands the contributor's commit on a new root,
/// which has no parent to diff against, so the walk `se/root/base..HEAD`
/// reaches a commit whose changed paths cannot be read.
#[test]
fn test_STR_040_commit_with_unreadable_paths_is_reported() {
    let root = baselined("unreadable-paths");
    sh(
        &root,
        "git checkout -q --orphan divergent && git -c user.name=contributor -c user.email=contributor@example.org commit -aqm 'pr: land a commit on a new root'",
    );
    let commit = head(&root);
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "a commit whose paths cannot be read must fail se check: {out}");
    assert!(out.contains(&commit[..7]), "the finding must name the commit: {out}");
    assert!(out.contains("cannot be read"), "the finding must be the unreadable-paths message: {out}");
    assert!(out.contains("EXT:"), "the finding must document the EXT:<commit> ledger key: {out}");

    // Counter-check: the review that clears any external change clears it.
    review(&root, &commit, &["pass"]);
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "a reviewed commit whose paths cannot be read is clear: {out}");
}

/// A commit whose diff git cannot run — the history walk lists it, but
/// `git::changed` itself fails — is an external change whose finding says
/// its changed paths cannot be read, never that it changed product or test
/// paths. This is the `git::changed` error branch of the unreadable-paths
/// message, next to the no-parent branch above. The fixture writes a commit
/// object directly, with a real parent but a tree object no object store
/// holds: `git log se/root/base..HEAD` walks it, because a log reads no
/// trees, while `git diff-tree`, which reads the trees, fails on it.
#[test]
fn test_STR_040_commit_whose_diff_cannot_run_is_reported_as_unreadable() {
    let root = baselined("diff-fails");
    sh(
        &root,
        "parent=$(git rev-parse HEAD); \
         c=$(printf 'tree 0123456789012345678901234567890123456789\\nparent %s\\nauthor contributor \
         <contributor@example.org> 1700000000 +0000\\ncommitter contributor \
         <contributor@example.org> 1700000000 +0000\\n\\npr: land a commit whose tree cannot be read\\n' \
         \"$parent\" | git hash-object -t commit -w --stdin --literally); \
         git update-ref \"refs/heads/$(git symbolic-ref --short HEAD)\" \"$c\"",
    );
    let commit = head(&root);
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "a commit whose diff cannot run must fail se check: {out}");
    assert!(out.contains(&commit[..7]), "the finding must name the commit: {out}");
    assert!(out.contains("cannot be read"), "the finding must be the unreadable-paths message: {out}");
    assert!(
        !out.contains("changed product or test paths"),
        "the finding must not claim paths changed that could not be read: {out}"
    );
    assert!(out.contains("EXT:"), "the finding must document the EXT:<commit> ledger key: {out}");

    // Counter-check: the review that clears any external change clears it.
    review(&root, &commit, &["pass"]);
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "a reviewed commit whose diff cannot run is clear: {out}");
}

/// A history walk that fails is a finding, never a silent pass: a walk that
/// cannot run cannot show there are no external commits. The contributor's
/// commit is on the branch, but HEAD is moved to an unborn branch, so the
/// walk `git log se/root/base..HEAD` fails, and `se check` reports the
/// baseline and git's error instead of treating the failure as "no external
/// commits"; `se gate` fails with it. Back on the born branch the walk runs
/// again, and the commit goes through the ordinary external-change path.
#[test]
fn test_STR_040_failed_history_walk_is_reported_not_passed_silently() {
    let root = baselined("walk-fails");
    let branch = git_branch(&root);
    edit_src(&root);
    outside(&root, "pr: speed up the export path");
    let commit = head(&root);
    // HEAD is moved to an unborn branch: the walk has no HEAD to walk from.
    sh(&root, "git checkout -q --orphan unborn");
    let err = git_log_error(&root, "se/root/base");

    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "a failed history walk must fail se check: {out}");
    assert!(out.contains("se/root/base"), "the finding must name the baseline: {out}");
    let error_named = names_the_git_error(&out, &err);
    assert!(error_named, "the finding must name the git error ({err}): {out}");
    let (code, out) = se(&root, &["gate", "fast"]);
    assert_ne!(code, 0, "a failed history walk must fail se gate: {out}");

    // Counter-check: back on the born branch the walk runs again, and the
    // contributor's commit is reported and cleared by a review like any other.
    sh(&root, &format!("git checkout -q {branch}"));
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "with the walk running, the external commit is reported again: {out}");
    assert!(out.contains(&commit[..7]), "the finding must name the external commit: {out}");
    review(&root, &commit, &["pass"]);
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "a reviewed external change passes once the walk runs: {out}");
}
