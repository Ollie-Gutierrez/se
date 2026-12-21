#![allow(non_snake_case)]
//! SYR-022, TSK-034 follow-up: an `inspects:` scope must name files. `se
//! check` reports an `inspects:` pattern that matches no file, counting files
//! only with the same expansion the scoped fingerprint uses, so a pattern that
//! matches only a directory cannot pin a signature to no code, while a pattern
//! like `dir/**` that reaches files passes. Every test drives the se binary on
//! a scratch git fixture project.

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

// The gate reports a passing test so its result is gate evidence.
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

// Reaches the files under src/ at any depth, so it names files and the scoped
// fingerprint covers exactly those files.
const TREE: &str = "## SYR-012 Inspects the tree
from: STR-001
derivation: d
rationale: r
class: functional
verify: D
criteria: c
inspects: src/**

The system shall save the inspected tree.
";

// A single file: the baseline the error cases start from.
const FILED: &str = "## SYR-010 Inspects a file
from: STR-001
derivation: d
rationale: r
class: functional
verify: D
criteria: c
inspects: src/inspected.rs

The system shall save the inspected file.
";

// Names the directory itself, not the file in it: no file matches, even
// though the directory is full of them.
const DIRECTORY: &str = "## SYR-011 Inspects the directory
from: STR-001
derivation: d
rationale: r
class: functional
verify: D
criteria: c
inspects: guides

The system shall save the inspected directory.
";

// `handbook` is a symlink naming a directory that is not there: the pattern
// matches it, but it is no file, so the pattern names no file.
const NONFILE: &str = "## SYR-013 Inspects a name that is no file
from: STR-001
derivation: d
rationale: r
class: functional
verify: D
criteria: c
inspects: handbook

The system shall save the inspected name.
";

// One pattern that reaches a file beside one that matches no file: each
// pattern in the list is judged on its own.
const MIXED: &str = "## SYR-014 Inspects a file and a name that is no file
from: STR-001
derivation: d
rationale: r
class: functional
verify: D
criteria: c
inspects: src/inspected.rs, handbook

The system shall save the inspected file and name.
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
    for d in ["se", "src/lib", "guides"] {
        std::fs::create_dir_all(root.join(d)).unwrap();
    }
    let w = |p: &str, s: &str| std::fs::write(root.join(p), s).unwrap();
    w("se/project-plan.md", SEMP);
    w("se/requirements.md", &format!("# Requirements\n\n{items}"));
    w("se/glossary.md", "# Glossary\n\ninspected: a file named by `inspects:`.\n");
    w("se/gate", GATE);
    w("src/inspected.rs", "pub fn inspected() -> u32 { 1 }\n");
    w("src/other.rs", "pub fn other() -> u32 { 2 }\n");
    w("src/lib/leaf.rs", "pub fn leaf() -> u32 { 3 }\n");
    w("guides/intro.md", "# Guide\n\nintro\n");
    w(".gitignore", "se/.results/\n");
    sh(&root, "chmod +x se/gate && git init -q && git add -A && git -c user.name=t -c user.email=t@t commit -qm init");
    root
}

fn requirements(root: &Path, items: &str) {
    std::fs::write(root.join("se/requirements.md"), format!("# Requirements\n\n{items}")).unwrap();
}

#[test]
fn test_SYR_022_inspects_pattern_matching_only_a_directory_fails_check() {
    // `guides` holds a file, but the pattern names the directory itself, so
    // no file matches: `se check` must fail and name the pattern.
    let root = project("directory", &format!("{PARENT}\n{FILED}"));
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "a pattern that reaches a file is not an error: {out}");
    requirements(&root, &format!("{PARENT}\n{FILED}\n{DIRECTORY}"));
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "a pattern matching only a directory must fail se check: {out}");
    assert!(out.contains("inspects"), "the error names the inspects attribute: {out}");
    assert!(out.contains("guides"), "the error names the pattern: {out}");
}

#[test]
fn test_SYR_022_dir_double_star_pattern_reaching_files_passes_check() {
    // `src/**` reaches the files under src/ at any depth: `se check` passes,
    // and the signed record is scoped to exactly the files it counted.
    let root = project("tree", &format!("{PARENT}\n{TREE}"));
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "a dir/** pattern that reaches files is not an error: {out}");
    assert_eq!(se(&root, &["sign", "SYR-012", "--result", "pass", "--by", "owner"]).0, 0);
    let (code, out) = se(&root, &["vcrm"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("SYR-012 satisfied"), "the scoped record starts fresh: {out}");

    // A file the pattern reaches only through ** changes: the record goes
    // stale, so the fingerprint hashes the same files check counted.
    std::fs::write(root.join("src/lib/leaf.rs"), "pub fn leaf() -> u32 { 9 }\n").unwrap();
    let (_, out) = se(&root, &["vcrm"]);
    assert!(out.contains("SYR-012 stale"), "a file reached by dir/** changed: {out}");

    // Back at its signed content the record is fresh again.
    std::fs::write(root.join("src/lib/leaf.rs"), "pub fn leaf() -> u32 { 3 }\n").unwrap();
    let (_, out) = se(&root, &["vcrm"]);
    assert!(out.contains("SYR-012 satisfied"), "the reached file is back at its signed content: {out}");

    // A change outside the scope leaves the scoped record fresh.
    std::fs::write(root.join("se/glossary.md"), "# Glossary\n\ninspected: changed.\n").unwrap();
    let (_, out) = se(&root, &["vcrm"]);
    assert!(out.contains("SYR-012 satisfied"), "a file outside the scope does not stale the record: {out}");
}

#[test]
fn test_SYR_022_inspects_pattern_matching_no_file_counts_files_only() {
    // `handbook` is a symlink naming a directory that is not there: the
    // pattern matches it, but it is no file. The scoped fingerprint filters
    // such matches out, so the pattern would pin the signature to no code;
    // `se check` must count files only, the same expansion, and report it.
    let root = project("no-file", &format!("{PARENT}\n{FILED}"));
    sh(&root, "ln -s nowhere handbook");
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "a match that is no file adds no error while nothing names it: {out}");

    requirements(&root, &format!("{PARENT}\n{NONFILE}"));
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "a pattern matching no file must fail se check: {out}");
    assert!(out.contains("inspects"), "the error names the inspects attribute: {out}");
    assert!(out.contains("handbook"), "the error names the pattern: {out}");

    // A good pattern beside the bad one does not hide it: each pattern in
    // the list is judged on its own.
    requirements(&root, &format!("{PARENT}\n{MIXED}"));
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "a pattern matching no file beside a good one must still fail se check: {out}");
    assert!(out.contains("handbook"), "the error names the pattern that matches no file: {out}");
}
