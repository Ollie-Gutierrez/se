//! Change control on baselined items (STR-019, STR-049).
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

fn sh(root: &Path, cmd: &str) {
    let ok = Command::new("sh").arg("-c").arg(cmd).current_dir(root).status().unwrap();
    assert!(ok.success(), "{cmd}");
}

/// Scratch git project with TSK-001 done, committed and tagged as a baseline.
fn baselined(_name: &str) -> common::TempProject {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/projects/basic");
    let dst = common::TempProject::new();
    copy(&src, &dst);
    let tasks = dst.join("se/tasks.md");
    let t = std::fs::read_to_string(&tasks).unwrap().replacen("status: todo", "status: done", 1);
    std::fs::write(&tasks, t).unwrap();
    sh(
        &dst,
        "git init -q && git config user.name t && git config user.email t@t && git add -A && git commit -qm base && git tag se/root/base",
    );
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

fn edit_requirement(root: &Path) {
    let p = root.join("se/requirements.md");
    let s = std::fs::read_to_string(&p).unwrap();
    std::fs::write(&p, format!("{s}\nChanged after baseline.\n")).unwrap();
}

#[test]
fn test_STR_019_uncited_change_to_baselined_item_fails() {
    let root = baselined("str019");
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "unchanged baseline must pass: {out}");
    edit_requirement(&root);
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("SYR-001"), "{out}");
}

#[test]
fn test_STR_019_change_cited_by_record_passes() {
    let root = baselined("str019ok");
    edit_requirement(&root);
    let p = root.join("se/changes.md");
    let s = std::fs::read_to_string(&p).unwrap();
    std::fs::write(&p, format!("{s}\n## CHG-001 Reword export\nfrom: SYR-001\n")).unwrap();
    let (_, out) = se(&root, &["check"]);
    assert!(!out.contains("baselined"), "{out}");
}

#[test]
fn test_STR_049_change_reopens_dependent_tasks() {
    let root = baselined("str049");
    let p = root.join("se/changes.md");
    let s = std::fs::read_to_string(&p).unwrap();
    std::fs::write(&p, format!("{s}\n## CHG-001 Reword export\nfrom: SYR-001\n")).unwrap();
    edit_requirement(&root);
    let (_, before) = se(&root, &["check"]);
    let tasks_before = std::fs::read_to_string(root.join("se/tasks.md")).unwrap();
    assert!(tasks_before.contains("status: done"), "check must not edit tasks: {before}");
    let _ = se(&root, &["reopen"]);
    let tasks = std::fs::read_to_string(root.join("se/tasks.md")).unwrap();
    let block = tasks.split("## TSK-002").next().unwrap();
    assert!(block.contains("status: todo"), "{tasks}");
}

#[test]
fn test_STR_019_unapproved_citing_chg_with_uncommitted_edit_is_not_flagged() {
    let root = baselined("str019unapproved");
    edit_requirement(&root);
    let p = root.join("se/changes.md");
    let s = std::fs::read_to_string(&p).unwrap();
    std::fs::write(&p, format!("{s}\n## CHG-001 Reword export\nfrom: SYR-001\n")).unwrap();
    let (_, out) = se(&root, &["check"]);
    assert!(!out.contains("unapproved"), "an uncommitted edit awaits approval: {out}");
    assert!(!out.contains("baselined-change"), "{out}");
}
