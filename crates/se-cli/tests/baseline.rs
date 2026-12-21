//! Baselines, volatility, key requirements, interface maturity (STR-047, STR-048, STR-024).
#![allow(non_snake_case)]

mod common;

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

fn sh(root: &Path, cmd: &str) {
    let ok = Command::new("sh").arg("-c").arg(cmd).current_dir(root).status().unwrap();
    assert!(ok.success(), "{cmd}");
}

fn se(root: &Path, args: &[&str]) -> (i32, String) {
    let out =
        Command::new(env!("CARGO_BIN_EXE_se")).args(args).current_dir(root).env_remove("SE_ROOT").output().unwrap();
    (
        out.status.code().unwrap(),
        format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)),
    )
}

const IF_MD: &str = "# Interfaces\n\n## IF-001 Export port\nbetween: EL-001, EL-002\nprovider: EL-001\nconsumer: EL-002\nmaturity: provisional\nverify: T\ncriteria: The port accepts a project.\n\nThe exporter shall provide the port.\n";

fn project() -> common::TempProject {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/projects/basic");
    let proj = common::TempProject::new();
    let dst = proj.path();
    copy(&src, dst);
    std::fs::write(dst.join("se/interfaces.md"), IF_MD).unwrap();
    sh(
        dst,
        "git init -q && git config user.name t && git config user.email t@t && git add -A && git commit -qm one && git tag se/root/one",
    );
    proj
}

fn append(root: &Path, file: &str, text: &str) {
    let p = root.join(file);
    let s = std::fs::read_to_string(&p).unwrap();
    std::fs::write(&p, format!("{s}\n{text}")).unwrap();
}

fn tag_two(root: &Path) {
    sh(root, "git add -A && git commit -qm two && git tag se/root/two");
}

#[test]
fn test_STR_047_volatility_counts_added_changed_removed() {
    let proj = project();
    let root = proj.path().to_path_buf();
    append(
        &root,
        "se/requirements.md",
        "## SYR-002 Import\nfrom: STR-001\nclass: functional\nverify: T\ncriteria: Imports.\n\nThe system shall import.\n",
    );
    let p = root.join("se/requirements.md");
    let s = std::fs::read_to_string(&p).unwrap().replace("Restates the need as an obligation.", "Reworded derivation.");
    std::fs::write(&p, s).unwrap();
    tag_two(&root);
    let (code, out) = se(&root, &["baseline", "report", "se/root/one", "se/root/two"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("added: 1"), "{out}");
    assert!(out.contains("changed: 1"), "{out}");
    assert!(out.contains("removed: 0"), "{out}");
}

#[test]
fn test_STR_047_volatility_counts_removed() {
    let proj = project();
    let root = proj.path().to_path_buf();
    let p = root.join("se/requirements.md");
    let s = std::fs::read_to_string(&p).unwrap();
    std::fs::write(&p, s.split("## SYR-001").next().unwrap()).unwrap();
    tag_two(&root);
    let (code, out) = se(&root, &["baseline", "report", "se/root/one", "se/root/two"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("removed: 1"), "{out}");
    assert!(out.contains("added: 0"), "{out}");
}

#[test]
fn test_STR_048_key_designation_listable() {
    let proj = project();
    let root = proj.path().to_path_buf();
    let (code, out) = se(&root, &["item", "list", "--key"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("SYR-001"), "{out}");
    assert!(!out.contains("STR-001"), "{out}");
}

#[test]
fn test_STR_048_absence_of_designation_is_reported() {
    let proj = project();
    let root = proj.path().to_path_buf();
    let (code, out) = se(&root, &["item", "show", "STR-001"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("key: no"), "{out}");
}

#[test]
fn test_STR_024_report_names_changed_interface() {
    let proj = project();
    let root = proj.path().to_path_buf();
    let p = root.join("se/interfaces.md");
    let s = std::fs::read_to_string(&p).unwrap().replace("provisional", "frozen");
    std::fs::write(&p, s).unwrap();
    tag_two(&root);
    let (code, out) = se(&root, &["baseline", "report", "se/root/one", "se/root/two"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("IF-001"), "{out}");
    assert!(out.contains("provisional") && out.contains("frozen"), "{out}");
}

#[test]
fn test_STR_024_maturity_change_without_chg_fails_check() {
    let proj = project();
    let root = proj.path().to_path_buf();
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "unchanged must pass: {out}");
    let p = root.join("se/interfaces.md");
    let s = std::fs::read_to_string(&p).unwrap().replace("provisional", "skeleton");
    std::fs::write(&p, s).unwrap();
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("IF-001") && out.contains("maturity"), "{out}");
}

#[test]
fn test_STR_024_a_longer_interface_id_does_not_clear_the_error() {
    let proj = project();
    let root = proj.path().to_path_buf();
    let s = std::fs::read_to_string(root.join("se/interfaces.md")).unwrap();
    std::fs::write(root.join("se/interfaces.md"), s.replace("provisional", "frozen")).unwrap();
    append(&root, "se/changes.md", "## CHG-001 Unrelated\nfrom: SYR-001\n\nIF-0010 is untouched.\n");
    let (code, out) = se(&root, &["check"]);
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("IF-001"), "{out}");
}

#[test]
fn test_STR_024_a_chg_clears_the_maturity_error() {
    let proj = project();
    let root = proj.path().to_path_buf();
    let s = std::fs::read_to_string(root.join("se/interfaces.md")).unwrap();
    std::fs::write(root.join("se/interfaces.md"), s.replace("provisional", "frozen")).unwrap();
    append(&root, "se/changes.md", "## CHG-001 Freeze the port\nfrom: IF-001\n");
    let (code, out) = se(&root, &["check"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn test_STR_024_report_names_a_deleted_interface() {
    let proj = project();
    let root = proj.path().to_path_buf();
    std::fs::write(root.join("se/interfaces.md"), "# Interfaces\n").unwrap();
    tag_two(&root);
    let (code, out) = se(&root, &["baseline", "report", "se/root/one", "se/root/two"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("IF-001 maturity: provisional -> none"), "{out}");
}
