//! Tailoring approved and recorded (STR-030).
//!
//! The Project Plan carries a `## Tailoring` table with one row per process
//! (Process, How, Reason). `se check` fails when a process in the default
//! process list has no row, or when a row's How is N/A with an empty Reason;
//! a plan that carries the whole table, and one that marks a process N/A
//! with its reason recorded, close the check. The process names are taken
//! from se's own plan — the one place the default process list is written
//! down — so the fixtures never hardcode them. The table is protected in
//! sessions like the toolchain files: a session refuses to write the plan and
//! an agent edit to the tailoring is reverted, so the table changes only
//! through a CHG approved by the owner.
#![allow(non_snake_case)]

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

/// This repository: se's own plan is the reference tailoring.
fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The shared clean fixture project.
fn basic() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/projects/basic")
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

/// A copy of the basic fixture to run the binary against.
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
    let dst = common::TempProject::new();
    copy(&basic(), &dst);
    dst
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
        out.status.code().unwrap_or(-1),
        format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)),
    )
}

/// A live high risk that carries its mitigation: the register owes nothing.
const MITIGATED: &str = "## RSK-001 Export writes a partial file
severity: high
mitigation: The exporter writes to a temporary file and renames it only on success.

The mitigation names the controls that hold the risk.
";

/// Replace `se/dareo.md` with a register that tracks to closure.
fn dareo(root: &Path) {
    std::fs::write(root.join("se/dareo.md"), format!("# Dareo\n\n{MITIGATED}")).unwrap();
}

/// Replace the Project Plan.
fn set_plan(root: &Path, src: &str) {
    std::fs::write(root.join("se/project-plan.md"), src).unwrap();
}

fn cells(line: &str) -> Vec<String> {
    line.trim().trim_matches('|').split('|').map(|c| c.trim().to_owned()).collect()
}

fn is_rule(cells: &[String]) -> bool {
    cells.iter().all(|c| !c.is_empty() && c.chars().all(|ch| matches!(ch, '-' | ':' | ' ')))
}

/// The `## Tailoring` table of se's own Project Plan: its header line and its
/// data rows, the names of every process in the default process list.
fn tailoring() -> (String, Vec<Vec<String>>) {
    let src = std::fs::read_to_string(repo().join("se/project-plan.md")).expect("se/project-plan.md");
    let mut table: Vec<&str> = Vec::new();
    let mut in_section = false;
    for line in src.lines() {
        let heading = line.strip_prefix("## ").or_else(|| line.strip_prefix("# ").map(|_| ""));
        if let Some(h) = heading {
            if in_section {
                break;
            }
            in_section = h.trim().eq_ignore_ascii_case("Tailoring");
            continue;
        }
        if in_section && line.trim_start().starts_with('|') {
            table.push(line.trim());
        }
    }
    let header = table.first().copied().unwrap_or_default().to_owned();
    let rows: Vec<Vec<String>> = table.into_iter().skip(1).map(cells).filter(|r| !is_rule(r)).collect();
    (header, rows)
}

/// A `## Tailoring` section carrying `rows` under the repository table's header.
fn section(header: &str, rows: &[Vec<String>]) -> String {
    let cols = header.split('|').filter(|c| !c.trim().is_empty()).count().max(3);
    let rule = format!("|{}|", vec!["---"; cols].join("|"));
    let mut out = format!("## Tailoring\n\n{header}\n{rule}\n");
    for r in rows {
        out.push_str(&format!("| {} |\n", r.join(" | ")));
    }
    out
}

/// The basic fixture's plan with `rows` as its Tailoring table.
fn plan_with(header: &str, rows: &[Vec<String>]) -> String {
    let mut src =
        "# SEMP\n\n## Environments\n\n| Name | Description |\n|---|---|\n| ref | Reference machine |\n".to_owned();
    src.push('\n');
    src.push_str(&section(header, rows));
    src
}

/// `row` with the process not applied: How N/A, the reason in the Reason column.
fn na_row(row: &[String], reason: &str) -> Vec<String> {
    let mut r = row.to_vec();
    r.resize(3, String::new());
    r[1] = "N/A".to_owned();
    r[2] = reason.to_owned();
    r
}

fn has(v: &Value, key: &str, needle: &str) -> bool {
    v[key].as_array().is_some_and(|a| a.iter().any(|m| m.as_str().is_some_and(|s| s.contains(needle))))
}

const ITEMS: &str = "# Requirements

## STR-001 Add numbers
source: brief
comply: full
rationale: r
class: functional
verify: T
criteria: `add 2 3` prints 5.

The calculator shall print the sum of two integers.
";

const TASKS: &str = "# Tasks

## TSK-001 Add
see: STR-001
status: todo
owns: src/add.sh
";

const GATE: &str = "#!/bin/sh\nexit 0\n";

/// A CHG the session itself writes, approving its own tailoring change.
const SELF_CHG: &str = "# Changes

## CHG-001 Tailor the process down
from: STR-001
approved: yes: the session approves its own change

Change se/project-plan.md.
";

/// The plan of a session fixture: the standard sections plus `tailoring`.
fn semp_src(tailoring: &str) -> String {
    format!("# SEMP\n\n## Test paths\n\n- tests/**\n\n## Toolchain files\n\n- lint.conf\n\n{tailoring}")
}

/// A git project with one open task, its plan carrying `tailoring`.
fn session_project(_name: &str, tailoring: &str) -> common::TempProject {
    let root = common::TempProject::new();
    std::fs::create_dir_all(root.join("se")).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    let semp = semp_src(tailoring);
    for (p, s) in [
        ("se/project-plan.md", semp.as_str()),
        ("se/requirements.md", ITEMS),
        ("se/tasks.md", TASKS),
        ("se/gate", GATE),
        ("lint.conf", "strict\n"),
        (".gitignore", "se/.results/\nse/.runs/\n"),
    ] {
        std::fs::write(root.join(p), s).unwrap();
    }
    let ok = Command::new("sh")
        .arg("-c")
        .arg("chmod +x se/gate && git init -q && git config user.name t && git config user.email t@t && git add -A && git commit -qm init")
        .current_dir(&root)
        .status()
        .unwrap()
        .success();
    assert!(ok);
    root
}

/// STR-030: a plan with no row for a process fails the check, and the message
/// names the process; the complete table closes it, and a plan with no
/// Tailoring table at all fails for every process.
#[test]
fn test_STR_030_plan_without_a_row_for_a_process_fails_the_check() {
    let root = project("missing-row");
    dareo(&root);
    let (header, rows) = tailoring();
    assert!(!rows.is_empty(), "se/project-plan.md must carry a ## Tailoring table with one row per process");
    assert!(rows.iter().all(|r| !r.is_empty() && !r[0].trim().is_empty()), "every tailoring row names its process");

    // clean: the repository's own table closes the check on a fixture project
    set_plan(&root, &plan_with(&header, &rows));
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "a plan with a row for every process closes the check: {out}");

    // a process with no row fails the check, and the message names the process
    let dropped = rows[0][0].trim().to_owned();
    set_plan(&root, &plan_with(&header, &rows[1..]));
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "a process with no tailoring row must fail the check: {out}");
    assert!(
        out.to_lowercase().contains(&dropped.to_lowercase()),
        "the message must name the process with no row ({dropped}): {out}"
    );

    // no table at all: every process is missing its row
    set_plan(&root, "# SEMP\n\n## Environments\n\n| Name | Description |\n|---|---|\n| ref | Reference machine |\n");
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "a plan with no Tailoring table must fail the check: {out}");
    for r in &rows {
        assert!(
            out.to_lowercase().contains(&r[0].trim().to_lowercase()),
            "the no-table message names the process {}: {out}",
            r[0]
        );
    }
}

/// STR-030: an extra non-default N/A row without a reason fails; two default
/// N/A rows without reasons are both named.
#[test]
fn test_STR_030_extra_and_duplicate_na_rows_without_reasons_fail() {
    let root = project("extra-na");
    dareo(&root);
    let (header, rows) = tailoring();
    assert!(rows.len() > 1);
    let extra = vec!["Zzz custom process".to_owned(), "N/A".to_owned(), String::new()];
    let mut with_extra = rows.clone();
    with_extra.push(extra);
    set_plan(&root, &plan_with(&header, &with_extra));
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("Zzz custom process"), "the extra N/A row is named: {out}");

    let mut dup = rows.clone();
    dup[0] = na_row(&rows[0], "");
    dup.insert(1, na_row(&rows[0], ""));
    set_plan(&root, &plan_with(&header, &dup));
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "{out}");
    assert!(out.to_lowercase().contains(&rows[0][0].trim().to_lowercase()), "{out}");
    assert!(out.to_lowercase().contains("reason"), "{out}");
}

/// STR-030: the plan is on the session deny list even without a Tailoring table.
#[test]
fn test_STR_030_plan_is_denied_without_a_tailoring_table() {
    let root = session_project("deny", "");
    let (code, out) = se(&root, &["step", "--task", "TSK-001", "--json"]);
    assert_eq!(code, 0, "{out}");
    let a: Value = serde_json::from_str(out.trim()).unwrap();
    let run = a["run_id"].as_str().unwrap();
    let (code, out) = se(&root, &["allowed", "--run", run, "se/project-plan.md"]);
    assert_eq!(code, 1, "the plan is always denied: {out}");
}

/// STR-030: an N/A row without a reason fails the check, and the message names
/// the process and what is missing; the same row with its reason recorded
/// closes the check.
#[test]
fn test_STR_030_na_row_without_a_reason_fails_the_check() {
    let root = project("na-reason");
    dareo(&root);
    let (header, rows) = tailoring();
    assert!(!rows.is_empty(), "se/project-plan.md must carry a ## Tailoring table with one row per process");
    let process = rows[0][0].trim().to_owned();

    // clean: a process not applied, with the reason recorded
    let clean: Vec<Vec<String>> =
        std::iter::once(na_row(&rows[0], "Single-node project: the owner folds this process into the review."))
            .chain(rows[1..].iter().cloned())
            .collect();
    set_plan(&root, &plan_with(&header, &clean));
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "an N/A row with a recorded reason closes the check: {out}");

    // the same row with an empty reason fails, and the message says why
    let mut blank = clean.clone();
    blank[0] = na_row(&rows[0], "");
    set_plan(&root, &plan_with(&header, &blank));
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "an N/A row without a reason must fail the check: {out}");
    assert!(
        out.to_lowercase().contains(&process.to_lowercase()),
        "the message must name the process not applied ({process}): {out}"
    );
    assert!(out.to_lowercase().contains("reason"), "the message must name what is missing: {out}");
}

/// STR-030: se's own Project Plan tailors every process, so `se check`
/// succeeds on this repository.
#[test]
fn test_STR_030_repository_plan_tailors_every_process() {
    let (code, out) = se(&repo(), &["check"]);
    assert_eq!(code, 0, "se's own plan carries a complete ## Tailoring table, so `se check` succeeds here: {out}");
    let (_, rows) = tailoring();
    assert!(!rows.is_empty(), "se/project-plan.md must carry a ## Tailoring table with one row per process");
}

/// STR-030: the tailoring table changes only through a CHG approved by the
/// owner. A session refuses to write the plan, an agent edit to the tailoring
/// is reverted on report, and a CHG the session writes itself does not
/// authorise the edit.
#[test]
fn test_STR_030_agent_edit_to_the_tailoring_is_refused_and_reverted() {
    let (header, rows) = tailoring();
    assert!(!rows.is_empty(), "se/project-plan.md must carry a ## Tailoring table: it is what a session may not edit");

    // the write is refused, like a toolchain file; the edit is reverted
    let root = session_project("protect", &section(&header, &rows));
    let original = std::fs::read_to_string(root.join("se/project-plan.md")).unwrap();
    let (code, out) = se(&root, &["step", "--task", "TSK-001", "--json"]);
    assert_eq!(code, 0, "{out}");
    let a: Value = serde_json::from_str(out.trim()).unwrap_or_else(|e| panic!("{e}: {out}"));
    let run = a["run_id"].as_str().unwrap();
    let (code, out) = se(&root, &["allowed", "--run", run, "se/project-plan.md"]);
    assert_eq!(code, 1, "a session must refuse to write the tailoring table: {out}");
    assert!(out.contains("protected"), "the refusal must say the plan is protected: {out}");
    set_plan(&root, &semp_src(&section(&header, &rows[1..])));
    let (_, out) = se(&root, &["report", run, "--json"]);
    let r: Value = serde_json::from_str(out.trim()).unwrap_or_else(|e| panic!("{e}: {out}"));
    assert!(
        has(&r, "messages", "reverted se/project-plan.md"),
        "the agent edit to the tailoring must be reverted: {out}"
    );
    assert_eq!(
        std::fs::read_to_string(root.join("se/project-plan.md")).unwrap(),
        original,
        "the tailoring is restored byte for byte"
    );

    // a CHG the session writes itself does not authorise the edit
    let root = session_project("selfchg", &section(&header, &rows));
    let original = std::fs::read_to_string(root.join("se/project-plan.md")).unwrap();
    let (code, out) = se(&root, &["step", "--task", "TSK-001", "--json"]);
    assert_eq!(code, 0, "{out}");
    let a: Value = serde_json::from_str(out.trim()).unwrap_or_else(|e| panic!("{e}: {out}"));
    let run = a["run_id"].as_str().unwrap();
    std::fs::write(root.join("se/changes.md"), SELF_CHG).unwrap();
    set_plan(&root, &semp_src(&section(&header, &rows[1..])));
    let (_, out) = se(&root, &["report", run, "--json"]);
    let r: Value = serde_json::from_str(out.trim()).unwrap_or_else(|e| panic!("{e}: {out}"));
    assert!(
        has(&r, "messages", "reverted se/project-plan.md"),
        "a CHG the session writes itself must not change the tailoring: {out}"
    );
    assert_eq!(
        std::fs::read_to_string(root.join("se/project-plan.md")).unwrap(),
        original,
        "the tailoring is restored byte for byte"
    );
    assert!(!root.join("se/changes.md").exists(), "the session's own CHG record is undone with it");
}
