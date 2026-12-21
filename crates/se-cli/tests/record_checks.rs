//! Record checks reject placeholders and loose values (STR-010, STR-033).
//!
//! Follow-up to the TSK-012, TSK-013 and TSK-015 reviews. `se check` treats
//! `mitigation: TBD` or `TBR` on a live high risk as no mitigation, accepts
//! only yes or no for `systemic:`, requires `enforced:` to name a relative
//! path to an existing file rather than a directory or an absolute path, and
//! reports a blank `retired:` line as an error instead of treating the item
//! as retired. A change record counts as approved only when the first word
//! of `approved:` is exactly `yes` (change.rs), so `approved: yesterday`
//! leaves an outside change unapproved.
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

fn sh(root: &Path, cmd: &str) {
    let ok = Command::new("sh").arg("-c").arg(cmd).current_dir(root).status().unwrap();
    assert!(ok.success(), "{cmd}");
}

/// Scratch git project with TSK-001 done, committed and tagged as a baseline.
fn baselined(name: &str) -> common::TempProject {
    let root = project(name);
    let tasks = root.join("se/tasks.md");
    let t = std::fs::read_to_string(&tasks).unwrap().replacen("status: todo", "status: done", 1);
    std::fs::write(&tasks, t).unwrap();
    sh(
        &root,
        "git init -q && git config user.name t && git config user.email t@t && git add -A && git commit -qm base && git tag se/root/base",
    );
    root
}

/// Replace `se/dareo.md` with the given register records.
fn dareo(root: &Path, records: &str) {
    std::fs::write(root.join("se/dareo.md"), format!("# Dareo\n\n{records}")).unwrap();
}

/// Replace `se/changes.md` with the given defect records.
fn defects(root: &Path, records: &str) {
    std::fs::write(root.join("se/changes.md"), format!("# Changes\n\n{records}")).unwrap();
}

/// Reword SYR-001, a baselined requirement, after the baseline.
fn edit_requirement(root: &Path) {
    let p = root.join("se/requirements.md");
    let s = std::fs::read_to_string(&p).unwrap();
    std::fs::write(&p, format!("{s}\nChanged after baseline.\n")).unwrap();
}

/// Append CHG-001 citing SYR-001 with the given `approved:` value.
fn add_chg(root: &Path, approved: &str) {
    let p = root.join("se/changes.md");
    let s = std::fs::read_to_string(&p).unwrap();
    let chg = format!(
        "
## CHG-001 Reword the export time statement
from: SYR-001
approved: {approved}

Change SYR-001 in se/requirements.md to reword the export time statement.
"
    );
    std::fs::write(&p, format!("{s}{chg}")).unwrap();
}

/// A commit made outside se: a contributor with no se session commits directly.
fn outside(root: &Path, msg: &str) {
    sh(root, &format!("git -c user.name=contributor -c user.email=contributor@example.org commit -aqm '{msg}'"));
}

/// A live high risk that carries its mitigation: it owes nothing.
const MITIGATED: &str = "## RSK-001 Export writes a partial file
severity: high
mitigation: The exporter writes to a temporary file and renames it only on success.

The mitigation names the controls that hold the risk.
";

/// A live high risk whose mitigation is a placeholder: it names no control.
const TBD_MITIGATION: &str = "## RSK-020 Export writes a partial file
severity: high
mitigation: TBD

The mitigation line is a placeholder, not a control.
";

/// A live high risk whose mitigation is to be resolved: it names no control.
const TBR_MITIGATION: &str = "## RSK-021 Gate script never runs
severity: high
mitigation: TBR

The mitigation line is to be resolved, not a control.
";

/// A retired high risk with its reason: not live, so it owes nothing.
const RETIRED_RISK: &str = "## RSK-002 Retired duplicate entry
severity: high
retired: Recorded twice by a retried script; this copy was retired.

No mitigation, but no longer live.
";

/// A high risk whose `retired:` line is blank: it is not retired.
const BLANK_RETIRED_RISK: &str = "## RSK-003 Retired line left blank
severity: high
mitigation: The exporter writes to a temporary file and renames it only on success.
retired:

The retired line is blank, so the risk is still live and owes its closure.
";

/// A systemic defect that names an existing check file by a relative path.
const CLOSED_DEFECT: &str = "## DEF-010 Duplicate titles on retried scripts
from: SYR-001
cause: A retried script allocates the next ID without checking the title, so the item is recorded twice.
systemic: yes
enforced: tests/export.rs

The class is closed by the check living in the named file.
";

/// A one-off defect: `systemic: no`, so it owes no check.
const ONE_OFF: &str = "## DEF-011 Label typo in one export
from: SYR-001
cause: A hand edit misspelled the label once.
systemic: no

A one-off defect is not a class, so no check is owed.
";

/// A defect whose `systemic:` value is neither yes nor no.
const MAYBE_SYSTEMIC: &str = "## DEF-012 Cause not classified
from: SYR-001
cause: The record does not say whether the cause is a class or a one-off.
systemic: maybe

Neither yes nor no.
";

/// A defect whose `enforced:` names a directory that exists.
const DIR_ENFORCED: &str = "## DEF-013 Check filed in a directory
from: SYR-001
cause: The record names a directory instead of the file that holds the check.
systemic: yes
enforced: src

The path exists, but it is a directory, not the file holding the check.
";

/// A retired systemic defect with its reason: not live, so it owes no check.
const RETIRED_DEFECT: &str = "## DEF-015 Retired duplicate of DEF-010
from: SYR-001
cause: A retried script allocated the next ID without checking the title.
systemic: yes
retired: Duplicate of DEF-010, recorded when the add was retried.

Superseded by DEF-010.
";

/// A systemic defect whose `retired:` line is blank: it is not retired.
const BLANK_RETIRED_DEFECT: &str = "## DEF-016 Retired line left blank
from: SYR-001
cause: A retried script allocated the next ID without checking the title.
systemic: yes
enforced: tests/export.rs
retired:

The retired line is blank, so the defect is still live and owes its check.
";

/// STR-033: a live high risk whose mitigation is a TBD or TBR placeholder has
/// no mitigation, so it cannot close; a risk naming its controls closes.
#[test]
fn test_STR_033_placeholder_mitigation_is_no_mitigation() {
    let root = project("mitigation");

    // clean: a live high risk that carries its mitigation closes
    dareo(&root, MITIGATED);
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "a high risk with a real mitigation closes: {out}");

    // `mitigation: TBD` names no control, so the risk stays unmitigated
    dareo(&root, &format!("{MITIGATED}{TBD_MITIGATION}"));
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "`mitigation: TBD` must fail the check: {out}");
    assert!(out.contains("RSK-020"), "the message must name the risk: {out}");
    assert!(out.to_lowercase().contains("mitigation"), "must name the mitigation: {out}");
    assert!(!out.contains("RSK-001"), "the mitigated risk must not be flagged: {out}");

    // `mitigation: TBR` is the same placeholder
    dareo(&root, &format!("{MITIGATED}{TBR_MITIGATION}"));
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "`mitigation: TBR` must fail the check: {out}");
    assert!(out.contains("RSK-021"), "the message must name the risk: {out}");
    assert!(!out.contains("RSK-001"), "the mitigated risk must not be flagged: {out}");
}

/// STR-033: a blank `retired:` line is an error, not a retirement.
#[test]
fn test_STR_033_blank_retired_line_is_an_error() {
    let root = project("blankrisk");

    // clean: a risk retired with its reason owes nothing
    dareo(&root, &format!("{MITIGATED}{RETIRED_RISK}"));
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "a risk retired with a reason closes: {out}");
    assert!(!out.contains("RSK-002"), "a retired risk must not be flagged: {out}");

    // a blank `retired:` line does not retire the risk
    dareo(&root, &format!("{MITIGATED}{BLANK_RETIRED_RISK}"));
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "a blank `retired:` line must be reported: {out}");
    assert!(out.contains("RSK-003"), "the message must name the risk: {out}");
    assert!(out.to_lowercase().contains("retir"), "must say the retirement is blank: {out}");
}

/// STR-010: `systemic:` accepts only yes or no.
#[test]
fn test_STR_010_systemic_accepts_only_yes_or_no() {
    let root = project("systemic");

    // clean: `yes` with its check file, and `no` for a one-off defect
    defects(&root, &format!("{CLOSED_DEFECT}{ONE_OFF}"));
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "`systemic: yes` with a check and `systemic: no` both close: {out}");

    // a value that is neither yes nor no is loose
    defects(&root, &format!("{CLOSED_DEFECT}{MAYBE_SYSTEMIC}"));
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "`systemic: maybe` must be rejected: {out}");
    assert!(out.contains("DEF-012"), "the message must name the defect: {out}");
    assert!(out.to_lowercase().contains("systemic"), "must name the attribute: {out}");
    assert!(!out.contains("DEF-010"), "the defect that closes must not be flagged: {out}");
}

/// STR-010: `enforced:` names a relative path to an existing file; a
/// directory or an absolute path does not close the defect.
#[test]
fn test_STR_010_enforced_names_a_relative_file() {
    let root = project("enforced");

    // clean: a relative path to an existing check file
    defects(&root, CLOSED_DEFECT);
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "a relative path to an existing check file closes: {out}");

    // a directory exists, but it is not the file holding the check
    defects(&root, &format!("{CLOSED_DEFECT}{DIR_ENFORCED}"));
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "`enforced: src` names a directory, not a file: {out}");
    assert!(out.contains("DEF-013"), "the message must name the defect: {out}");
    assert!(!out.contains("DEF-010"), "the defect that closes must not be flagged: {out}");

    // an absolute path is not relative to the project, even when the file exists
    let abs_record = format!(
        "## DEF-014 Check named by an absolute path
from: SYR-001
cause: The record names the check file by a path from the filesystem root.
systemic: yes
enforced: {}

The file exists, but the path is not relative to the project.
",
        root.join("tests/export.rs").display()
    );
    defects(&root, &format!("{CLOSED_DEFECT}{abs_record}"));
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "an absolute path is not relative to the project: {out}");
    assert!(out.contains("DEF-014"), "the message must name the defect: {out}");
    assert!(!out.contains("DEF-010"), "the defect that closes must not be flagged: {out}");
}

/// STR-010: a blank `retired:` line is an error, not a retirement; the
/// defect stays live and keeps owing its check.
#[test]
fn test_STR_010_blank_retired_line_is_an_error() {
    let root = project("blankdefect");

    // clean: a defect retired with its reason owes no check
    defects(&root, &format!("{CLOSED_DEFECT}{RETIRED_DEFECT}"));
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "a defect retired with a reason closes: {out}");
    assert!(!out.contains("DEF-015"), "a retired defect must not be flagged: {out}");

    // a blank `retired:` line does not retire the defect
    defects(&root, &format!("{CLOSED_DEFECT}{BLANK_RETIRED_DEFECT}"));
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "a blank `retired:` line must be reported: {out}");
    assert!(out.contains("DEF-016"), "the message must name the defect: {out}");
    assert!(out.to_lowercase().contains("retir"), "must say the retirement is blank: {out}");
}

/// STR-026 (change.rs): a change record counts as approved only when the
/// first word of `approved:` is exactly `yes`, so `approved: yesterday`
/// leaves an outside change unapproved.
#[test]
fn test_STR_026_approved_yesterday_does_not_approve_a_change_record() {
    // `approved: yesterday` is not the owner's yes: the change stays unapproved
    let root = baselined("yesterday");
    edit_requirement(&root);
    add_chg(&root, "yesterday: the owner approved the change yesterday");
    outside(&root, "pr: reword the export time statement");
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "`approved: yesterday` must not approve the change: {out}");
    assert!(out.contains("unapproved-change"), "must report the unapproved change: {out}");
    assert!(out.contains("SYR-001"), "the finding must name the changed item: {out}");

    // counter-check: `approved: yes` approves it
    let root = baselined("approved");
    edit_requirement(&root);
    add_chg(&root, "yes: owner approved the change");
    outside(&root, "pr: reword the export time statement");
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "a change record the owner approved must pass the check: {out}");
}
