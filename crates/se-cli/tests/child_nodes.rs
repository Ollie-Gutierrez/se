//! Decomposition into systems of interest (STR-022).
//!
//! A two-level fixture project: the parent node's `se/` tree at the project
//! root, and child systems of interest as sub-node directories that each
//! contain their own `se/` holding the requirements allocated from the
//! parent. A parent requirement records the child it is allocated to with
//! `alloc: <child>`; the child's input requirements live in
//! `<child>/se/requirements.md` and derive from the allocated parent through
//! `from:`. `se check` verifies that each child's input requirements are
//! exactly the set allocated to it: a requirement allocated to a child but
//! missing from it, and an input requirement the parent allocated elsewhere,
//! are errors naming the requirement and the child.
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

/// The pristine text of a file in the copied fixture.
fn text(root: &Path, p: &str) -> String {
    std::fs::read_to_string(root.join(p)).unwrap()
}

fn write(root: &Path, p: &str, content: &str) {
    std::fs::create_dir_all(root.join(p).parent().unwrap()).unwrap();
    std::fs::write(root.join(p), content).unwrap();
}

/// Parent requirements: SYR-010 is allocated to the `engine` child system and
/// SYR-011 to the `bus` child system, recorded with `alloc:`.
const PARENT: &str = "## SYR-010 Engine export
from: STR-001
derivation: Allocates the export behaviour to the engine system of interest.
rationale: The engine child system owns the export path.
class: functional
verify: T
criteria: The engine writes the export within its allocation.
alloc: engine

The exporter shall write the export for the engine.

## SYR-011 Bus transfer
from: STR-001
derivation: Allocates the transfer behaviour to the bus system of interest.
rationale: The bus child system owns the transfer path.
class: functional
verify: T
criteria: The bus transfers the export within its allocation.
alloc: bus

The bus shall transfer the export.
";

/// The engine's input requirements: exactly the set the parent allocated to
/// it, each derived from its allocated parent through `from:`.
const ENGINE_INPUTS: &str = "# Requirements

## SSR-010 Engine export input
from: SYR-010
derivation: Allocated from the parent as the engine's input requirement.
rationale: The engine owes the parent the export behaviour.

The engine shall write the export.
";

/// The bus's input requirements: exactly the set the parent allocated to it.
const BUS_INPUTS: &str = "# Requirements

## SSR-011 Bus transfer input
from: SYR-011
derivation: Allocated from the parent as the bus's input requirement.
rationale: The bus owes the parent the transfer behaviour.

The bus shall transfer the export.
";

/// A further allocation: SYR-012 goes to the bus, not the engine.
const PARENT_HANDOVER: &str = "## SYR-012 Bus handover
from: STR-001
derivation: Allocates the handover behaviour to the bus system of interest.
rationale: The bus child system owns the handover.
class: functional
verify: T
criteria: The bus hands the export over within its allocation.
alloc: bus

The bus shall hand the export over.
";

/// An input requirement the parent did not allocate to the engine: SSR-012
/// derives from SYR-012, which the parent allocated to the bus.
const ENGINE_HANDOVER: &str = "## SSR-012 Engine handover input
from: SYR-012
derivation: Pulls the handover behaviour into the engine as well.
rationale: The engine claims work the parent allocated elsewhere.

The engine shall hand the export over.
";

/// The bus's own input requirement for SYR-012, so the bus stays exact and
/// only the engine's set is wrong.
const BUS_HANDOVER: &str = "## SSR-013 Bus handover input
from: SYR-012
derivation: Allocated from the parent as the bus's input requirement.
rationale: The bus owes the parent the handover behaviour.

The bus shall hand the export over.
";

/// A two-level project: the parent allocates SYR-010 to the `engine` child
/// system and SYR-011 to the `bus` child system, and each child carries
/// exactly its allocated set as input requirements in its own `se/`.
fn two_level(root: &Path) {
    let base = text(root, "se/requirements.md");
    write(root, "se/requirements.md", &format!("{base}\n{PARENT}"));
    write(root, "engine/se/requirements.md", ENGINE_INPUTS);
    write(root, "bus/se/requirements.md", BUS_INPUTS);
}

/// STR-022: a two-level project whose children carry exactly the sets the
/// parent allocated to them runs and closes the check.
#[test]
fn test_STR_022_exact_allocation_match_closes_the_check() {
    let root = project("clean");
    two_level(&root);

    // guard: the allocation match is live — the same project with the
    // engine's input requirements dropped must fail, so a clean exit below
    // means the child systems were read and matched, not ignored
    let guard = project("clean-guard");
    two_level(&guard);
    write(&guard, "engine/se/requirements.md", "# Requirements\n");
    let (code, out) = se(&guard, &["check"]);
    assert_ne!(code, 0, "guard: a child missing its allocated requirement must fail: {out}");
    assert!(out.contains("SYR-010"), "guard: the failure must name the missing allocation: {out}");

    // the two-level project runs, reading the child systems' input
    // requirements as items of the project
    let (code, out) = se(&root, &["status"]);
    assert_eq!(code, 0, "the two-level project must run: {out}");
    assert!(out.contains("SSR"), "the children's input requirements must be read as items: {out}");

    // each child's input requirements are exactly the set allocated to it
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "children matching their allocated sets must close the check: {out}");
}

/// STR-022: a requirement the parent allocated to a child but missing from
/// that child's input requirements is an error naming the requirement and the
/// child.
#[test]
fn test_STR_022_missing_allocated_requirement_in_child_is_an_error() {
    let root = project("missing");
    two_level(&root);

    // the engine carries no input requirement for SYR-010, which the parent
    // allocated to it
    write(&root, "engine/se/requirements.md", "# Requirements\n");

    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "a child missing an allocated requirement must fail the check: {out}");
    assert!(out.contains("SYR-010"), "the message must name the requirement allocated to the child: {out}");
    assert!(out.contains("engine"), "the message must name the child system: {out}");
    assert!(out.to_lowercase().contains("allocat"), "the message must speak of allocation: {out}");
    assert!(!out.contains("SSR-011"), "a child matching its allocation must not be flagged: {out}");
}

/// STR-022: an input requirement in a child that the parent allocated
/// elsewhere is an unallocated extra in that child and an error.
#[test]
fn test_STR_022_unallocated_extra_requirement_in_child_is_an_error() {
    let root = project("extra");
    two_level(&root);

    // the parent allocates SYR-012 to the bus; the engine carries an input
    // requirement for it anyway, and the bus carries its own, so only the
    // engine's set is wrong
    let parent = text(&root, "se/requirements.md");
    write(&root, "se/requirements.md", &format!("{parent}\n{PARENT_HANDOVER}"));
    let engine = text(&root, "engine/se/requirements.md");
    write(&root, "engine/se/requirements.md", &format!("{engine}\n{ENGINE_HANDOVER}"));
    let bus = text(&root, "bus/se/requirements.md");
    write(&root, "bus/se/requirements.md", &format!("{bus}\n{BUS_HANDOVER}"));

    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "a child carrying an unallocated extra requirement must fail the check: {out}");
    assert!(out.contains("SSR-012"), "the message must name the extra requirement in the child: {out}");
    assert!(out.contains("engine"), "the message must name the child system: {out}");
    assert!(out.to_lowercase().contains("allocat"), "the message must speak of allocation: {out}");
    assert!(!out.contains("SSR-011"), "a child matching its allocation must not be flagged: {out}");
}

/// STR-022: an `alloc:` naming several children keeps every one of them.
#[test]
fn test_STR_022_multi_child_alloc_keeps_every_child() {
    let root = project("multi");
    let base = text(&root, "se/requirements.md");
    let shared = PARENT.replace("alloc: engine", "alloc: engine, bus");
    let shared = shared.split("## SYR-011").next().unwrap().to_owned();
    write(&root, "se/requirements.md", &format!("{base}\n{shared}"));
    write(&root, "engine/se/requirements.md", ENGINE_INPUTS);
    write(&root, "bus/se/requirements.md", &ENGINE_INPUTS.replace("SSR-010", "SSR-011"));
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "every child named by alloc: owns the requirement: {out}");

    // the bus drops its input: the first-named child alone must not satisfy it
    write(&root, "bus/se/requirements.md", "# Requirements\n");
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("SYR-010") && out.contains("bus"), "{out}");
}

/// STR-022: a third-level allocation resolves relative to the allocating node.
#[test]
fn test_STR_022_third_level_alloc_resolves_relative_to_allocating_node() {
    let root = project("third");
    two_level(&root);
    let rationale = "rationale: The engine owes the parent the export behaviour.\n";
    let engine = ENGINE_INPUTS.replace(rationale, &format!("{rationale}alloc: pump\n"));
    write(&root, "engine/se/requirements.md", &engine);
    write(
        &root,
        "engine/pump/se/requirements.md",
        "# Requirements\n\n## SSR-020 Pump export input\nfrom: SSR-010\nderivation: Allocated from the engine.\nrationale: The pump owes the engine the export.\n\nThe pump shall write the export.\n",
    );
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "a pump under the engine closes the allocation: {out}");

    write(&root, "engine/pump/se/requirements.md", "# Requirements\n");
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("SSR-010") && out.contains("pump"), "{out}");
}
