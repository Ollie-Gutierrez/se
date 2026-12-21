//! Full lifecycle stages (STR-029).
//!
//! The Project Plan names the stages a project runs through in a
//! `## Lifecycle` (or `## Stages`) table, one row per stage: the stage,
//! the gate that closes it, and where the project stands — `passed` (the
//! gate passed and the project moved on), `failed` (the gate failed),
//! `current` (the project is working in the stage) or empty (not
//! reached). Stage names are drawn from the recognised lifecycle —
//! problem definition, requirements and design, integration,
//! verification, transition and validation — and the rows appear in that
//! order. `se check` rejects a plan that names a stage outside the
//! recognised set, lists the stages out of order, or marks a stage
//! `passed` or `current` while a stage named before it is not `passed`:
//! a gate that has not passed, or has failed, blocks the move to the
//! next stage. A plan with no such section names no stages and owes
//! nothing.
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

/// The shared clean fixture project.
fn basic() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/projects/basic")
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
        out.status.code().unwrap(),
        format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)),
    )
}

/// One row of the lifecycle table: the stage, the gate that closes it,
/// and where the project stands.
type Row = (&'static str, &'static str, &'static str);

/// The recognised stages in lifecycle order, each with the gate that
/// closes it in the fixture projects.
const STAGES: [(&str, &str); 6] = [
    ("Problem definition", "StRR"),
    ("Requirements and design", "SDR"),
    ("Integration", "IRR"),
    ("Verification", "TRR"),
    ("Transition", "PDR"),
    ("Validation", "FCA"),
];

/// The basic fixture's plan with a `## Lifecycle` (or `## Stages`) table
/// carrying `rows` under the header (Stage, Gate, Status).
fn set_lifecycle(root: &Path, title: &str, rows: &[Row]) {
    let base = std::fs::read_to_string(basic().join("se/project-plan.md")).expect("fixture plan");
    let mut plan = format!("{base}\n## {title}\n\n| Stage | Gate | Status |\n|---|---|---|\n");
    for (stage, gate, status) in rows {
        plan.push_str(&format!("| {stage} | {gate} | {status} |\n"));
    }
    std::fs::write(root.join("se/project-plan.md"), plan).unwrap();
}

/// The full lifecycle with the first `passed` stages passed, the stage
/// `current` in progress (when named), the rest not reached.
fn progression(passed: usize, current: Option<usize>) -> Vec<Row> {
    STAGES
        .iter()
        .enumerate()
        .map(|(n, (stage, gate))| {
            let status = if n < passed {
                "passed"
            } else if Some(n) == current {
                "current"
            } else {
                ""
            };
            (*stage, *gate, status)
        })
        .collect()
}

/// The full lifecycle with the first stage's gate carrying `status`, the
/// project standing on the second stage when `moved`, no other stage
/// reached.
fn after_first(status: &'static str, moved: bool) -> Vec<Row> {
    let second = if moved { "current" } else { "" };
    vec![
        ("Problem definition", "StRR", status),
        ("Requirements and design", "SDR", second),
        ("Integration", "IRR", ""),
        ("Verification", "TRR", ""),
        ("Transition", "PDR", ""),
        ("Validation", "FCA", ""),
    ]
}

/// STR-029: a project moves through each stage the plan names, in order.
/// The plan names its stages before work starts, the project stands on
/// the first stage, then advances one stage each time the gate before it
/// passes, through to the closed lifecycle. `## Stages` is the same
/// section under its other name, and a plan may name a subset of the
/// recognised stages.
#[test]
fn test_STR_029_valid_progression_through_named_stages() {
    let root = project("valid");

    // a plan with no lifecycle section names no stages and owes nothing
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "the basic fixture's plan carries no lifecycle section, so nothing is owed: {out}");

    // guard: the lifecycle check is live — moving to the second stage
    // without the first gate passing is rejected
    set_lifecycle(&root, "Lifecycle", &progression(0, Some(1)));
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "guard: advancing past a gate that has not passed must fail the check: {out}");

    // the plan names its stages before the project enters the first one
    set_lifecycle(&root, "Lifecycle", &progression(0, None));
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "a plan that names stages without entering them must pass the check: {out}");

    // one stage at a time: every earlier gate passed, the project in the next
    for (current, (stage, _)) in STAGES.iter().enumerate() {
        set_lifecycle(&root, "Lifecycle", &progression(current, Some(current)));
        let (code, out) = se(&root, &["check"]);
        assert_eq!(
            code, 0,
            "a project standing on '{stage}' with every earlier gate passed must pass the check: {out}"
        );
    }

    // the last gate passes and the lifecycle is closed
    set_lifecycle(&root, "Lifecycle", &progression(STAGES.len(), None));
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "a lifecycle with every gate passed must close the check: {out}");

    // `## Stages` is the same section under its other name, and the plan
    // may name a subset of the recognised stages
    set_lifecycle(
        &root,
        "Stages",
        &[("Problem definition", "StRR", "passed"), ("Requirements and design", "SDR", "current")],
    );
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "`## Stages` names the same lifecycle under its other name: {out}");
}

/// STR-029: a stage outside the recognised lifecycle is rejected by name,
/// and the same plan with the recognised stage name closes the check.
#[test]
fn test_STR_029_unknown_stage_name_is_rejected() {
    let root = project("unknown");

    set_lifecycle(&root, "Lifecycle", &[("Problem definition", "StRR", "passed"), ("Fabrication", "FRR", "current")]);
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "a stage outside the recognised lifecycle must fail the check: {out}");
    assert!(out.contains("Fabrication"), "the message must name the unknown stage: {out}");
    assert!(out.to_lowercase().contains("stage"), "the message must speak of stages: {out}");

    set_lifecycle(
        &root,
        "Lifecycle",
        &[("Problem definition", "StRR", "passed"), ("Requirements and design", "SDR", "current")],
    );
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "the recognised stage name closes the check: {out}");
}

/// STR-029: the named stages appear in lifecycle order — Integration
/// listed before Requirements and design is rejected naming both stages,
/// and the same stages reordered close the check.
#[test]
fn test_STR_029_stages_out_of_order_are_rejected() {
    let root = project("order");

    set_lifecycle(
        &root,
        "Lifecycle",
        &[("Problem definition", "StRR", "passed"), ("Integration", "IRR", ""), ("Requirements and design", "SDR", "")],
    );
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "stages listed out of lifecycle order must fail the check: {out}");
    assert!(
        out.contains("Integration") && out.contains("Requirements and design"),
        "the message must name both stages: {out}"
    );
    assert!(out.to_lowercase().contains("order"), "the message must speak of order: {out}");

    set_lifecycle(
        &root,
        "Lifecycle",
        &[("Problem definition", "StRR", "passed"), ("Requirements and design", "SDR", ""), ("Integration", "IRR", "")],
    );
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "the stages in lifecycle order close the check: {out}");
}

/// STR-029: a gate that has failed — or has not passed — blocks the move
/// to the next stage, naming the stage and the gate that blocks; the
/// project standing on the failed stage is clean, and the move is clean
/// once the gate has passed.
#[test]
fn test_STR_029_failed_gate_blocks_transition_to_the_next_stage() {
    let root = project("blocked");

    // the StRR gate failed and the plan still moved on
    set_lifecycle(&root, "Lifecycle", &after_first("failed", true));
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "a failed gate must block the move to the next stage: {out}");
    assert!(out.contains("Problem definition"), "the message must name the stage whose gate blocks: {out}");
    assert!(out.contains("StRR"), "the message must name the gate that blocks: {out}");
    assert!(out.contains("Requirements and design"), "the message must name the stage the project moved to: {out}");
    assert!(out.to_lowercase().contains("gate"), "the message must speak of the gate: {out}");

    // the gate has not passed at all — the move is just as rejected
    set_lifecycle(&root, "Lifecycle", &after_first("", true));
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "advancing past a gate that has not passed must fail the check: {out}");
    assert!(out.contains("Problem definition"), "the message must name the stage whose gate blocks: {out}");

    // a failed gate blocks the move, not the project: standing on the
    // stage is clean
    set_lifecycle(&root, "Lifecycle", &after_first("failed", false));
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "a project standing on the stage whose gate failed must pass the check: {out}");

    // the gate passes and the same move is clean
    set_lifecycle(&root, "Lifecycle", &after_first("passed", true));
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "the move is clean once the earlier gate has passed: {out}");
}
