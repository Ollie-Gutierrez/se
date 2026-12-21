//! Involvement, questions and elicitation through the `se` binary.
#![allow(non_snake_case)]

use std::path::{Path, PathBuf};
use std::process::Command;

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

fn scratch(_name: &str) -> common::TempProject {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/projects/basic");
    let dst = common::TempProject::new();
    copy(&src, &dst);
    dst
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
    let out =
        Command::new(env!("CARGO_BIN_EXE_se")).args(args).current_dir(root).env_remove("SE_ROOT").output().unwrap();
    (
        out.status.code().unwrap(),
        format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)),
    )
}

fn ok(root: &Path, args: &[&str]) -> String {
    let (c, o) = se(root, args);
    assert_eq!(c, 0, "{args:?}: {o}");
    o
}

fn walk(p: &Path) -> Vec<PathBuf> {
    let mut v = vec![];
    for e in std::fs::read_dir(p).unwrap().flatten() {
        let q = e.path();
        if q.is_dir() {
            v.extend(walk(&q));
        } else {
            v.push(q);
        }
    }
    v
}

#[test]
fn test_STR_032_child_question_waits_others_continue() {
    let root = scratch("str032");
    ok(&root, &["involvement", "set", "child", "owner"]);
    ok(&root, &["involvement", "set", "other", "agents"]);
    ok(&root, &["question", "add", "--node", "child", "Which export formats?"]);
    ok(&root, &["question", "add", "--node", "other", "Which log level?"]);
    let waiting = ok(&root, &["question", "list", "--waiting"]);
    assert!(waiting.contains("Which export formats?"), "{waiting}");
    assert!(!waiting.contains("Which log level?"), "{waiting}");
    ok(&root, &["question", "answer", "QST-2", "Info."]);
    ok(&root, &["involvement", "set", "child", "agents"]);
    let waiting = ok(&root, &["question", "list", "--waiting"]);
    assert!(!waiting.contains("Which export formats?"), "{waiting}");
}

#[test]
fn test_STR_032_default_is_owner() {
    let root = scratch("str032d");
    ok(&root, &["question", "add", "--node", "fresh", "Anything?"]);
    assert!(ok(&root, &["question", "list", "--waiting"]).contains("Anything?"));
}

#[test]
fn test_STR_011_need_traces_to_answered_question() {
    let root = scratch("str011");
    ok(&root, &["question", "add", "--node", "child", "What must it do?"]);
    let (c, o) = se(&root, &["elicit", "need", "--question", "QST-1", "--text", "It exports."]);
    assert_ne!(c, 0, "unanswered must fail: {o}");
    ok(&root, &["question", "answer", "QST-1", "Export data."]);
    let o = ok(&root, &["elicit", "need", "--question", "QST-1", "--text", "It exports."]);
    assert!(o.contains("NEED-"), "{o}");
    let (c, o) = se(&root, &["check"]);
    assert_eq!(c, 0, "{o}");
}

#[test]
fn test_STR_011_check_rejects_need_citing_unanswered() {
    let root = scratch("str011c");
    ok(&root, &["question", "add", "--node", "child", "Q?"]);
    ok(&root, &["question", "answer", "QST-1", "ZANSWERZ"]);
    ok(&root, &["elicit", "need", "--question", "QST-1", "--text", "Need text."]);
    let mut changed = false;
    for e in walk(&root) {
        if let Ok(s) = std::fs::read_to_string(&e)
            && s.contains("QST-1")
            && s.contains("ZANSWERZ")
        {
            std::fs::write(&e, s.replace("ZANSWERZ", "")).unwrap();
            changed = true;
        }
    }
    assert!(changed, "questions not persisted as text");
    let (c, o) = se(&root, &["check"]);
    assert_ne!(c, 0, "{o}");
    assert!(o.contains("QST-1"), "{o}");
}

#[test]
fn test_STR_012_playback_before_validated() {
    let root = scratch("str012");
    ok(&root, &["question", "add", "--node", "child", "Q?"]);
    ok(&root, &["question", "answer", "QST-1", "A."]);
    let o = ok(&root, &["elicit", "need", "--question", "QST-1", "--text", "Need text."]);
    let id = o
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric() && c != '-'))
        .find(|w| w.starts_with("NEED-"))
        .unwrap()
        .to_string();
    let (c, o) = se(&root, &["item", "set", &id, "--set", "status=validated"]);
    assert_ne!(c, 0, "validated before playback must fail: {o}");
    ok(&root, &["need", "playback", &id]);
    ok(&root, &["item", "set", &id, "--set", "status=validated"]);
}
