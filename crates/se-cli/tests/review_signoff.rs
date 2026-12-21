//! Sign-off line matching at planned gates (STR-028): case, trailing text and look-alike signers.
#![allow(non_snake_case)]

use std::path::Path;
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

fn project(_name: &str, record: &str) -> common::TempProject {
    let dir = common::TempProject::new();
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
