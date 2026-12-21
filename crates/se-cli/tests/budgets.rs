//! Budget roll-up checked (STR-025).
//!
//! A budget is a numeric `budget:` attribute on an item in
//! `se/requirements.md` or `se/design.md`; a parent item's budget is
//! allocated to the children that derive from it through `from:`. `se check`
//! sums the child budgets and, when the children together exceed the parent,
//! reports an error naming both the parent budget value and the child sum.
//! Children that sum within the parent, or exactly to it, owe nothing.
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
    std::fs::write(root.join(p), content).unwrap();
}

/// Requirements records: a parent budget of 100 (`SYR-010`) allocated to two
/// children (`SSR-010`, `SSR-011`) carrying the given budgets.
fn mass_records(first: u32, second: u32) -> String {
    format!(
        "## SYR-010 Avionics mass budget
from: STR-001
derivation: Allocates the parent mass budget to the child systems.
rationale: A mass overrun surfaces at integration if it is never rolled up.
class: constraint
verify: A
criteria: Child mass budgets sum to at most the parent mass budget.
budget: 100
kind: budget

The avionics shall keep the child mass budgets within the parent budget.

## SSR-010 Flight computer mass
from: SYR-010
derivation: First slice of the avionics mass budget.
budget: {first}
kind: budget

The flight computer shall stay within its mass budget.

## SSR-011 Data recorder mass
from: SYR-010
derivation: Second slice of the avionics mass budget.
budget: {second}
kind: budget

The data recorder shall stay within its mass budget.
"
    )
}

/// A second parent (`SYR-011`, budget 50) whose children sum to 45, within it.
const POWER_WITHIN: &str = "## SYR-011 Avionics power budget
from: STR-001
derivation: Allocates the parent power budget to the child systems.
rationale: A power overrun surfaces at integration if it is never rolled up.
class: constraint
verify: A
criteria: Child power budgets sum to at most the parent power budget.
budget: 50
kind: budget

The avionics shall keep the child power budgets within the parent budget.

## SSR-012 Sensor power
from: SYR-011
derivation: First slice of the avionics power budget.
budget: 20
kind: budget

The sensor shall stay within its power budget.

## SSR-013 Bus power
from: SYR-011
derivation: Second slice of the avionics power budget.
budget: 25
kind: budget

The bus shall stay within its power budget.
";

/// Design records: a parent element budget of 500 (`EL-010`) allocated to two
/// child elements (`EL-011`, `EL-012`) carrying the given budgets.
fn chassis_records(first: u32, second: u32) -> String {
    format!(
        "## EL-010 Exporter chassis
from: SYR-001
derivation: Allocates the parent element budget to the child elements.
budget: 500
kind: budget

## EL-011 Chassis frame
from: EL-010
derivation: First slice of the chassis element budget.
budget: {first}
kind: budget

## EL-012 Chassis panel
from: EL-010
derivation: Second slice of the chassis element budget.
budget: {second}
kind: budget
"
    )
}

/// STR-025: children that together exceed the parent budget are reported with
/// both the parent budget value and the child sum; a parent whose children
/// stay within it is not reported.
#[test]
fn test_STR_025_child_budget_exceeding_parent_is_reported_with_both_values() {
    let root = project("exceed");
    let base = text(&root, "se/requirements.md");

    // 60 + 70 = 130 exceeds the parent budget of 100; 20 + 25 = 45 stays
    // within the second parent budget of 50
    write(&root, "se/requirements.md", &format!("{base}\n{}\n{POWER_WITHIN}", mass_records(60, 70)));
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "children summing above the parent budget must fail the check: {out}");
    assert!(out.contains("SYR-010"), "the message must name the exceeded parent: {out}");
    assert!(out.contains("100"), "the message must carry the parent budget value: {out}");
    assert!(out.contains("130"), "the message must carry the child sum: {out}");
    assert!(out.to_lowercase().contains("budget"), "the message must speak of budgets: {out}");
    assert!(!out.contains("SYR-011"), "a parent whose children stay within it must not be flagged: {out}");
}

/// STR-025: children that sum within the parent budget close the check.
#[test]
fn test_STR_025_child_budget_within_parent_is_clean() {
    let root = project("within");
    let base = text(&root, "se/requirements.md");

    // guard: the roll-up is live — the same records with an exceeding sum fail
    write(&root, "se/requirements.md", &format!("{base}\n{}", mass_records(60, 70)));
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "guard: the exceeding budget must be reported: {out}");

    // 60 + 30 = 90 stays within the parent budget of 100
    write(&root, "se/requirements.md", &format!("{base}\n{}", mass_records(60, 30)));
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "children summing within the parent budget must close the check: {out}");
}

/// STR-025: children that sum exactly to the parent budget close the check.
#[test]
fn test_STR_025_child_budget_equal_to_parent_is_clean() {
    let root = project("equal");
    let base = text(&root, "se/requirements.md");

    // guard: the roll-up is live — the same records with an exceeding sum fail
    write(&root, "se/requirements.md", &format!("{base}\n{}", mass_records(60, 70)));
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "guard: the exceeding budget must be reported: {out}");

    // 60 + 40 = 100 meets the parent budget of 100 exactly
    write(&root, "se/requirements.md", &format!("{base}\n{}", mass_records(60, 40)));
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "children summing exactly to the parent budget must close the check: {out}");
}

/// STR-025: element budgets in `se/design.md` roll up the same way — an
/// exceeding sum is reported with both values, and a within or equal sum
/// closes the check.
#[test]
fn test_STR_025_element_budgets_roll_up_in_design() {
    let root = project("elements");
    let base = text(&root, "se/design.md");

    // 300 + 300 = 600 exceeds the parent element budget of 500
    write(&root, "se/design.md", &format!("{base}\n{}", chassis_records(300, 300)));
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "child elements summing above the parent budget must fail the check: {out}");
    assert!(out.contains("EL-010"), "the message must name the exceeded parent element: {out}");
    assert!(out.contains("500"), "the message must carry the parent budget value: {out}");
    assert!(out.contains("600"), "the message must carry the child sum: {out}");

    // 300 + 150 = 450 stays within the parent element budget of 500
    write(&root, "se/design.md", &format!("{base}\n{}", chassis_records(300, 150)));
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "child elements summing within the parent budget must close the check: {out}");

    // 300 + 200 = 500 meets the parent element budget of 500 exactly
    write(&root, "se/design.md", &format!("{base}\n{}", chassis_records(300, 200)));
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "child elements summing exactly to the parent budget must close the check: {out}");
}

fn decimal_records(first: &str, second: &str) -> String {
    mass_records(0, 0)
        .replace("budget: 100", "budget: 0.3")
        .replace("budget: 0\nkind: budget\n\nThe flight", &format!("budget: {first}\nkind: budget\n\nThe flight"))
        .replace("budget: 0\nkind: budget\n\nThe data", &format!("budget: {second}\nkind: budget\n\nThe data"))
}

/// STR-025: decimal budgets summing exactly to the parent are not flagged.
#[test]
fn test_STR_025_decimal_budgets_summing_exactly_are_clean() {
    let root = project("decimal");
    let base = text(&root, "se/requirements.md");

    // guard: the roll-up is live on decimals
    write(&root, "se/requirements.md", &format!("{base}\n{}", decimal_records("0.2", "0.2")));
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "guard: 0.4 exceeds 0.3: {out}");

    write(&root, "se/requirements.md", &format!("{base}\n{}", decimal_records("0.1", "0.2")));
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "0.1 + 0.2 meets 0.3 exactly: {out}");
}

/// STR-025: a non-numeric child budget is warned about, not silently
/// skipped, and the warning does not fail the check.
#[test]
fn test_STR_025_non_numeric_child_budget_warns() {
    let root = project("nonnumeric");
    let base = text(&root, "se/requirements.md");
    write(&root, "se/requirements.md", &format!("{base}\n{}", decimal_records("0.1", "heavy")));
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "a non-numeric budget is a warning, not an error: {out}");
    assert!(out.contains("SSR-011"), "the warning must name the child: {out}");
    assert!(out.to_lowercase().contains("warn"), "a non-numeric budget is a warning: {out}");
}

/// STR-025: the warning fires even when the parent's own budget is not a
/// number, so no child budget leaves the roll-up silently.
#[test]
fn test_STR_025_non_numeric_child_under_non_numeric_parent_warns() {
    let root = project("nonnumeric-parent");
    let base = text(&root, "se/requirements.md");
    let records = decimal_records("0.1", "heavy").replace("budget: 0.3", "budget: unmeasured");
    write(&root, "se/requirements.md", &format!("{base}\n{records}"));
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "a non-numeric budget is a warning, not an error: {out}");
    assert!(out.contains("SSR-011"), "the warning must name the child: {out}");
    assert!(out.contains("SYR-010"), "the warning must name the parent it is left out of: {out}");
    assert!(out.to_lowercase().contains("warn"), "a non-numeric budget is a warning: {out}");
    let _ = std::fs::remove_dir_all(&root);
}
