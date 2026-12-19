//! Reviews and owner sign-off at planned gates (STR-027, STR-028).
#![allow(non_snake_case)]

use std::path::{Path, PathBuf};
use std::process::Command;

fn root(name: &str, plan: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("se-rv-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("se/reviews")).unwrap();
    std::fs::write(dir.join("se/project-plan.md"), plan).unwrap();
    dir
}

fn se(root: &Path, args: &[&str]) -> (i32, String) {
    let out =
        Command::new(env!("CARGO_BIN_EXE_se")).args(args).current_dir(root).env_remove("SE_ROOT").output().unwrap();
    (
        out.status.code().unwrap(),
        format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)),
    )
}

const PLAN: &str = "# SEMP\n\n## Gates\n\n| Gate | Owner sign-off |\n|---|---|\n| SRR | no |\n| PDR | yes |\n";

#[test]
fn test_STR_027_gate_without_review_record_fails() {
    let r = root("027a", PLAN);
    let (code, out) = se(&r, &["review", "check", "SRR"]);
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("SRR") && out.to_lowercase().contains("review"), "{out}");
}

#[test]
fn test_STR_027_gate_with_review_record_passes() {
    let r = root("027b", PLAN);
    std::fs::write(r.join("se/reviews/SRR.md"), "# Review SRR\n\nreviewer: independent\nresult: pass\n").unwrap();
    let (code, out) = se(&r, &["review", "check", "SRR"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn test_STR_027_unplanned_gate_name_rejected() {
    let r = root("027c", PLAN);
    let (code, out) = se(&r, &["review", "check", "NOPE"]);
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("NOPE"), "{out}");
}

#[test]
fn test_STR_028_owner_gate_without_signoff_fails() {
    let r = root("028a", PLAN);
    std::fs::write(r.join("se/reviews/PDR.md"), "# Review PDR\n\nreviewer: independent\nresult: pass\n").unwrap();
    let (code, out) = se(&r, &["review", "check", "PDR"]);
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("PDR") && out.to_lowercase().contains("sign-off"), "{out}");
}

#[test]
fn test_STR_028_owner_gate_with_signoff_passes() {
    let r = root("028b", PLAN);
    std::fs::write(
        r.join("se/reviews/PDR.md"),
        "# Review PDR\n\nreviewer: independent\nresult: pass\nsign-off: owner\n",
    )
    .unwrap();
    let (code, out) = se(&r, &["review", "check", "PDR"]);
    assert_eq!(code, 0, "{out}");
}
