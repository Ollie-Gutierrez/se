//! Risks and assumptions tracked to closure (STR-033).
//!
//! A live high risk with no mitigation, and a live assumption that a passed
//! gate still relies on while it is unconfirmed, are each reported by
//! `se check`. Risks and assumptions are items in `se/dareo.md`: an RSK
//! carries severity and mitigation, an ASM carries status and its confirm
//! method, and the reliance of a passed gate is recorded on the ASM as
//! `relied-on-after: <gate>`.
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

/// Replace `se/dareo.md` with the given register records.
fn dareo(root: &Path, records: &str) {
    std::fs::write(root.join("se/dareo.md"), format!("# Dareo\n\n{records}")).unwrap();
}

/// A live high risk that carries its mitigation: it owes nothing.
const MITIGATED: &str = "## RSK-001 Export writes a partial file
severity: high
mitigation: The exporter writes to a temporary file and renames it only on success.

The mitigation names the controls that hold the risk.

";

/// A live high risk with no mitigation at all: reported.
const NO_MITIGATION: &str = "## RSK-002 Model rewrites the export
severity: high

No mitigation is named.

";

/// A live high risk whose mitigation line is empty: reported.
const BLANK_MITIGATION: &str = "## RSK-003 Gate script never runs
severity: high
mitigation:

The mitigation line is left blank.

";

/// A retired high risk: not live, so it owes no mitigation.
const RETIRED_RISK: &str = "## RSK-004 Retired duplicate entry
severity: high
retired: Recorded twice by a retried script; this copy was retired.

No mitigation, but no longer live.

";

/// A live unconfirmed assumption no gate relies on: it owes nothing yet.
const UNRELIED: &str = "## ASM-001 Export stays under 10 MB
status: open

To be confirmed by measuring the reference project.

";

/// A confirmed assumption a passed gate relied on: closed.
const CONFIRMED: &str = "## ASM-002 Gate runs on the reference runner
status: confirmed
relied-on-after: full

Confirmed by the first full gate run on the reference runner.

";

/// A live unconfirmed assumption a passed gate still relies on: reported.
const RELIED: &str = "## ASM-003 Harness runs the gate script faithfully
status: open
relied-on-after: full

The full gate passed and its results are still trusted on this assumption.

";

/// A retired assumption: not live, so it owes no confirmation.
const RETIRED_ASM: &str = "## ASM-004 Retired duplicate entry
status: open
relied-on-after: full
retired: Recorded twice by a retried script; this copy was retired.

Not live, so nothing is owed.

";

/// STR-033: an open high risk with no mitigation is reported; risks with
/// mitigations, and retired risks, owe nothing.
#[test]
fn test_STR_033_open_high_risk_without_mitigation_is_reported() {
    let root = project("risk");

    // clean: a live high risk that carries its mitigation closes
    dareo(&root, MITIGATED);
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "a high risk with a mitigation closes: {out}");

    // a live high risk with no mitigation at all is reported
    dareo(&root, &format!("{MITIGATED}{NO_MITIGATION}"));
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "a live high risk with no mitigation must fail the check: {out}");
    assert!(out.contains("RSK-002"), "the message must name the risk: {out}");
    assert!(out.to_lowercase().contains("mitigation"), "the message must name what is missing: {out}");
    assert!(!out.contains("RSK-001"), "the mitigated risk must not be flagged: {out}");

    // a live high risk whose mitigation line is empty is reported
    dareo(&root, &format!("{MITIGATED}{BLANK_MITIGATION}"));
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "a live high risk with an empty mitigation must fail the check: {out}");
    assert!(out.contains("RSK-003"), "the message must name the risk: {out}");
    assert!(!out.contains("RSK-001"), "the mitigated risk must not be flagged: {out}");

    // a retired high risk is not live, so it owes no mitigation
    dareo(&root, &format!("{MITIGATED}{RETIRED_RISK}"));
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "a retired risk is not live and owes no mitigation: {out}");
    assert!(!out.contains("RSK-004"), "a retired risk must not be flagged: {out}");
}

/// STR-033: a live assumption that a passed gate still relies on while it is
/// unconfirmed is reported; unrelied, confirmed and retired ones are not.
#[test]
fn test_STR_033_assumption_relied_on_after_the_gate_is_reported() {
    let root = project("assumption");

    // clean: an open assumption nothing relies on, and a confirmed one
    dareo(&root, &format!("{UNRELIED}{CONFIRMED}"));
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "assumptions that are confirmed or not relied on close: {out}");

    // a live unconfirmed assumption the full gate still relies on is reported
    dareo(&root, &format!("{UNRELIED}{CONFIRMED}{RELIED}"));
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "the reliance is reported without failing the check: {out}");
    assert!(out.contains("ASM-003"), "the message must name the assumption: {out}");
    assert!(!out.contains("ASM-001"), "an assumption no gate relies on must not be flagged: {out}");
    assert!(!out.contains("ASM-002"), "a confirmed assumption must not be flagged: {out}");

    // a retired assumption is not live, so it owes no confirmation
    dareo(&root, &format!("{UNRELIED}{CONFIRMED}{RETIRED_ASM}"));
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "a retired assumption is not live and owes no confirmation: {out}");
    assert!(!out.contains("ASM-004"), "a retired assumption must not be flagged: {out}");
}

/// STR-033: this repository's register tracks to closure; its live high risks
/// all carry mitigations, so `se check` succeeds on the repository.
#[test]
fn test_STR_033_repository_register_tracks_to_closure() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (code, out) = se(&repo, &["check"]);
    assert_eq!(code, 0, "the repository's risks and assumptions track to closure: {out}");
}
