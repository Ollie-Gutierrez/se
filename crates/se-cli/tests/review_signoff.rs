//! Sign-off line matching at planned gates (STR-028): case, trailing text and look-alike signers.
#![allow(non_snake_case)]

use std::path::{Path, PathBuf};
use std::process::Command;

fn project(name: &str, record: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("se-rs-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("se/reviews")).unwrap();
    std::fs::write(
        dir.join("se/project-plan.md"),
        "# SEMP\n\n## Gates\n\n| Gate | Owner sign-off |\n|---|---|\n| StRR | yes |\n",
    )
    .unwrap();
    std::fs::write(dir.join("se/reviews/strr-1.md"), record).unwrap();
    dir
}

fn check(root: &Path) -> i32 {
    Command::new(env!("CARGO_BIN_EXE_se"))
        .args(["review", "check", "StRR"])
        .current_dir(root)
        .env_remove("SE_ROOT")
        .status()
        .unwrap()
        .code()
        .unwrap()
}

#[test]
fn test_STR_028_signoff_matches_any_case_and_allows_trailing_text() {
    assert_eq!(check(&project("case", "STRR 1 signed by STK-001 (the owner). Baseline: tag.\n")), 0);
}

#[test]
fn test_STR_028_look_alike_signer_is_not_a_signoff() {
    assert_ne!(check(&project("alike", "StRR 1 signed by STK-0010\n")), 0);
    assert_ne!(check(&project("alike2", "StRR 1 signed by STK-001x\n")), 0);
}
