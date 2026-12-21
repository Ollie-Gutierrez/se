//! Plan checks under change control (STR-030, STR-029): tailoring changes
//! since the latest baseline need an approved CHG citing se/project-plan.md;
//! an unreadable plan is reported; lifecycle statuses and duplicates.
#![allow(non_snake_case)]

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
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

const MITIGATED: &str = "# Dareo

## RSK-001 Export writes a partial file
severity: high
mitigation: The exporter writes to a temporary file and renames it only on success.

The mitigation names the controls that hold the risk.
";

/// The plan section named `name` of se's own plan, verbatim.
fn own_section(name: &str) -> String {
    let src = std::fs::read_to_string(repo().join("se/project-plan.md")).expect("se/project-plan.md");
    let mut out = String::new();
    let mut inside = false;
    for line in src.lines() {
        if line.starts_with("# ") || line.starts_with("## ") {
            inside = line.trim_start_matches('#').trim().eq_ignore_ascii_case(name);
        }
        if inside {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

fn plan_src(extra: &str) -> String {
    format!(
        "# SEMP\n\n## Environments\n\n| Name | Description |\n|---|---|\n| ref | Reference machine |\n\n{}\n{extra}",
        own_section("Tailoring")
    )
}

/// A committed git project whose plan is clean, tagged as baseline se/root/base.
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

fn git_project(_name: &str) -> common::TempProject {
    let dst = common::TempProject::new();
    copy(&repo().join("tests/fixtures/projects/basic"), &dst);
    std::fs::write(dst.join("se/dareo.md"), MITIGATED).unwrap();
    std::fs::write(dst.join("se/project-plan.md"), plan_src("")).unwrap();
    let ok = Command::new("sh")
        .arg("-c")
        .arg("git init -q && git config user.name t && git config user.email t@t && git add -A && git commit -qm base && git tag se/root/base")
        .current_dir(&dst)
        .status()
        .unwrap()
        .success();
    assert!(ok);
    dst
}

fn set_plan(root: &Path, src: &str) {
    std::fs::write(root.join("se/project-plan.md"), src).unwrap();
}

/// The tailoring table with its first data row's How column changed.
fn changed_tailoring(root: &Path) -> String {
    let src = std::fs::read_to_string(root.join("se/project-plan.md")).unwrap();
    let mut done = false;
    let mut out = Vec::new();
    let mut in_tab = false;
    for line in src.lines() {
        if line.starts_with("## ") {
            in_tab = line.contains("Tailoring");
        }
        let mut l = line.to_owned();
        if in_tab && !done && line.trim_start().starts_with('|') && !line.contains("---") && !line.contains("Process") {
            let mut c: Vec<String> = line.trim().trim_matches('|').split('|').map(|x| x.trim().to_owned()).collect();
            c.resize(3, String::new());
            c[1] = "changed how this is applied".into();
            l = format!("| {} |", c.join(" | "));
            done = true;
        }
        out.push(l);
    }
    assert!(done, "se/project-plan.md must carry tailoring rows");
    out.join("\n") + "\n"
}

#[test]
fn test_STR_030_tailoring_change_since_baseline_needs_an_approved_chg() {
    let root = git_project("chg");
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "unchanged tailoring closes the check: {out}");

    let changed = changed_tailoring(&root);
    set_plan(&root, &changed);
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "a tailoring change with no CHG must fail: {out}");
    assert!(out.contains("project-plan.md") && out.contains("CHG"), "the message names the plan and CHG: {out}");

    // an unapproved CHG does not authorise it
    let chg = |approved: &str| {
        format!("# Changes\n\n## CHG-001 Tailor\nfrom: STR-001\n{approved}\nChange se/project-plan.md.\n")
    };
    std::fs::write(root.join("se/changes.md"), chg("")).unwrap();
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "an unapproved CHG must not authorise it: {out}");

    // an approved CHG citing the plan does
    std::fs::write(root.join("se/changes.md"), chg("approved: yes: the owner agreed\n")).unwrap();
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "an approved CHG citing se/project-plan.md authorises it: {out}");

    // an approved CHG that cites something else does not
    std::fs::write(
        root.join("se/changes.md"),
        "# Changes\n\n## CHG-001 Other\nfrom: STR-001\napproved: yes: ok\n\nChange something else.\n",
    )
    .unwrap();
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "a CHG not citing the plan does not authorise it: {out}");
}

#[test]
fn test_STR_030_unreadable_plan_is_reported_not_skipped() {
    let root = git_project("unreadable");
    std::fs::write(root.join("se/project-plan.md"), [0xffu8, 0xfe, 0xfd, 0x00, 0xff]).unwrap();
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "a plan that cannot be read must fail the check: {out}");
    assert!(out.contains("project-plan.md"), "the message names the plan: {out}");
}

fn lifecycle(rows: &[(&str, &str, &str)]) -> String {
    let mut s = String::from("## Lifecycle\n\n| Stage | Gate | Status |\n|---|---|---|\n");
    for (a, b, c) in rows {
        s.push_str(&format!("| {a} | {b} | {c} |\n"));
    }
    s
}

#[test]
fn test_STR_029_unrecognised_status_is_reported() {
    let root = git_project("status");
    set_plan(&root, &plan_src(&lifecycle(&[("Problem definition", "StRR", "bogusstatus")])));
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "an unrecognised status must fail: {out}");
    assert!(out.contains("bogusstatus"), "the message names the status: {out}");
}

#[test]
fn test_STR_029_duplicate_stage_is_named_a_duplicate() {
    let root = git_project("dup");
    set_plan(
        &root,
        &plan_src(&lifecycle(&[
            ("Problem definition", "StRR", "passed"),
            ("Requirements and design", "SDR", ""),
            ("Problem definition", "StRR", ""),
        ])),
    );
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "{out}");
    assert!(out.to_lowercase().contains("duplicate"), "the duplicate is named as such: {out}");
}
