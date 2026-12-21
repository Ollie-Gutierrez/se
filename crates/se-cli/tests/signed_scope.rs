#![allow(non_snake_case)]
//! SYR-022: a signed record is judged against the files its item names as
//! inspected (`inspects:`), and against all code when the item names none.
//! Gate results are never scoped, and a pattern matching no file is an error.
//! Every test drives the se binary on a scratch git fixture project.

use std::path::Path;
use std::process::Command;

fn sh(dir: &Path, cmd: &str) {
    let ok = Command::new("sh").arg("-c").arg(cmd).current_dir(dir).status().unwrap().success();
    assert!(ok, "{cmd}");
}

fn se(root: &Path, args: &[&str]) -> (i32, String) {
    let out =
        Command::new(env!("CARGO_BIN_EXE_se")).args(args).current_dir(root).env_remove("SE_ROOT").output().unwrap();
    (
        out.status.code().unwrap(),
        format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)),
    )
}

const SEMP: &str = "# SEMP

## Environments

| Name | Description |
|---|---|
| ref | CI runner |

## Evidence adapters

| Name | Input | Command | Fixture |
|---|---|---|---|
| junit | se/.results/**/*.xml | builtin:junit | |

## Tailoring

| Process | How | Reason |
|---|---|---|
| Stakeholder needs and requirements | Full | |
| Architecture and design decisions | Full | |
| Verification and gate checks | Full | |
| Technical reviews | Full | |
| Configuration management and change control | Full | |
| Risk and assumption management | Full | |
| Tailoring | Full | |
| Corpus as a requirements source | N/A | Descoped per DEC-005 |
";

// The gate reports a passing test for SYR-003 so its result is gate evidence.
const GATE: &str = r#"#!/bin/sh
printf '<testsuite><testcase name="test_SYR_003_unscoped_gate"/></testsuite>' > "$SE_RESULTS/junit.xml"
"#;

const PARENT: &str = "## STR-001 Saves
source: brief
comply: full
rationale: r
class: functional

The system shall save.
";

// Names the files it is signed against: one code file, one se/ file.
const SCOPED: &str = "## SYR-001 Inspected save
from: STR-001
derivation: d
rationale: r
class: functional
verify: D
criteria: c
inspects: src/inspected.rs, se/glossary.md

The system shall save the inspected files.
";

// Names nothing, so it is judged against all code.
const WHOLE: &str = "## SYR-002 Whole tree save
from: STR-001
derivation: d
rationale: r
class: functional
verify: D
criteria: c

The system shall save the whole tree.
";

// Carries inspects: but is verified by the gate, which is never scoped.
const TESTED: &str = "## SYR-003 Unscoped gate
from: STR-001
derivation: d
rationale: r
class: functional
verify: T
criteria: c
inspects: src/inspected.rs

The system shall save under test.
";

// Names a pattern that matches no file in the project.
const PHANTOM: &str = "## SYR-009 Phantom save
from: STR-001
derivation: d
rationale: r
class: functional
verify: D
criteria: c
inspects: docs/missing-*.md

The system shall save a file that does not exist.
";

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

fn project(_name: &str, items: &str) -> common::TempProject {
    let root = common::TempProject::new();
    for d in ["se", "src"] {
        std::fs::create_dir_all(root.join(d)).unwrap();
    }
    let w = |p: &str, s: &str| std::fs::write(root.join(p), s).unwrap();
    w("se/project-plan.md", SEMP);
    w("se/requirements.md", &format!("# Requirements\n\n{items}"));
    w("se/glossary.md", "# Glossary\n\ninspected: a file named by `inspects:`.\n");
    w("se/gate", GATE);
    w("src/inspected.rs", "pub fn inspected() -> u32 { 1 }\n");
    w("src/other.rs", "pub fn other() -> u32 { 2 }\n");
    w(".gitignore", "se/.results/\n");
    sh(&root, "chmod +x se/gate && git init -q && git add -A && git -c user.name=t -c user.email=t@t commit -qm init");
    root
}

#[test]
fn test_SYR_022_scoped_record_stays_fresh_after_an_unrelated_code_change() {
    let root = project("unrelated", &format!("{PARENT}\n{SCOPED}\n{WHOLE}"));
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "an inspects pattern that matches files is not an error: {out}");
    assert_eq!(se(&root, &["sign", "SYR-001", "--result", "pass", "--by", "owner"]).0, 0);
    assert_eq!(se(&root, &["sign", "SYR-002", "--result", "pass", "--by", "owner"]).0, 0);
    let (code, out) = se(&root, &["vcrm", "--strict"]);
    assert_eq!(code, 0, "both signed records start fresh: {out}");

    // A code file the item does not inspect changes: the scoped record stays
    // satisfied while the record without inspects: is judged against all code.
    std::fs::write(root.join("src/other.rs"), "pub fn other() -> u32 { 3 }\n").unwrap();
    let (_, out) = se(&root, &["vcrm"]);
    assert!(out.contains("SYR-001 satisfied"), "scoped record stays fresh: {out}");
    assert!(out.contains("SYR-002 stale"), "no inspects means all code: {out}");
}

#[test]
fn test_SYR_022_scoped_record_goes_stale_when_an_inspected_file_changes() {
    let root = project("inspected", &format!("{PARENT}\n{SCOPED}\n{WHOLE}"));
    assert_eq!(se(&root, &["sign", "SYR-001", "--result", "pass", "--by", "owner"]).0, 0);
    assert_eq!(se(&root, &["sign", "SYR-002", "--result", "pass", "--by", "owner"]).0, 0);
    let (_, out) = se(&root, &["vcrm"]);
    assert!(out.contains("SYR-001 satisfied") && out.contains("SYR-002 satisfied"), "{out}");

    // A change to an inspected code file stales the scoped record.
    std::fs::write(root.join("src/inspected.rs"), "pub fn inspected() -> u32 { 7 }\n").unwrap();
    let (_, out) = se(&root, &["vcrm"]);
    assert!(out.contains("SYR-001 stale"), "the inspected code file changed: {out}");

    // Back at its signed content the record is fresh again.
    std::fs::write(root.join("src/inspected.rs"), "pub fn inspected() -> u32 { 1 }\n").unwrap();
    let (_, out) = se(&root, &["vcrm"]);
    assert!(out.contains("SYR-001 satisfied"), "the inspected file is back to its signed content: {out}");

    // A change to an inspected file under se/ stales it too; the record
    // without inspects: is still judged against all code, se/ excluded.
    std::fs::write(root.join("se/glossary.md"), "# Glossary\n\ninspected: changed.\n").unwrap();
    let (_, out) = se(&root, &["vcrm"]);
    assert!(out.contains("SYR-001 stale"), "the inspected se/ file changed: {out}");
    assert!(out.contains("SYR-002 satisfied"), "a se/ file change does not touch the whole tree: {out}");
}

#[test]
fn test_SYR_022_gate_results_are_never_scoped() {
    let root = project("gate", &format!("{PARENT}\n{SCOPED}\n{TESTED}"));
    let (code, out) = se(&root, &["gate", "full"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(se(&root, &["sign", "SYR-001", "--result", "pass", "--by", "owner"]).0, 0);
    let (code, out) = se(&root, &["vcrm", "--strict"]);
    assert_eq!(code, 0, "gate evidence and the signed record start fresh: {out}");
    assert!(out.contains("SYR-003 satisfied"), "{out}");

    // A code file no inspected pattern names changes: the gate result is still
    // judged against all code, while the signed record is judged by its scope.
    std::fs::write(root.join("src/other.rs"), "pub fn other() -> u32 { 3 }\n").unwrap();
    let (_, out) = se(&root, &["vcrm"]);
    assert!(out.contains("SYR-003 stale"), "gate results are never scoped: {out}");
    assert!(out.contains("SYR-001 satisfied"), "the scoped signed record is still fresh: {out}");
}

#[test]
fn test_SYR_022_inspects_pattern_matching_no_file_is_a_check_error() {
    let root = project("empty-pattern", &format!("{PARENT}\n{SCOPED}"));
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "patterns that match files are fine: {out}");

    let requirements = format!("# Requirements\n\n{PARENT}\n{SCOPED}\n{PHANTOM}");
    std::fs::write(root.join("se/requirements.md"), requirements).unwrap();
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "a pattern matching no file must fail se check: {out}");
    assert!(out.contains("inspects"), "the error names the inspects attribute: {out}");
    assert!(out.contains("docs/missing-*.md"), "the error names the empty pattern: {out}");
}
