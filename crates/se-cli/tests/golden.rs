#![allow(non_snake_case)]
//! Golden tests: run commands against fixture projects and compare stdout and
//! exit code with `tests/fixtures/projects/<name>/expected/<case>.txt`.
//! Regenerate with `UPDATE_GOLDEN=1 cargo test`, then review the diff.

use std::path::PathBuf;
use std::process::Command;

const CASES: &[(&str, &str, &[&str])] = &[
    ("basic", "check", &["check"]),
    ("basic", "check-strict", &["check", "--strict"]),
    ("basic", "status", &["status"]),
    ("basic", "trace", &["trace"]),
    ("basic", "impact-str", &["impact", "STR-001"]),
    ("basic", "fmt-check", &["fmt", "--check"]),
    ("broken", "check", &["check"]),
    ("broken", "check-json", &["check", "--json"]),
    ("broken", "lint", &["lint"]),
    ("basic", "lint", &["lint"]),
    ("broken", "impact-missing", &["impact", "SYR-404"]),
];

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/projects")
}

#[test]
fn test_SYR_017_golden_outputs_covering_SYR_008_009_012_013_014() {
    let update = std::env::var_os("UPDATE_GOLDEN").is_some();
    let mut failures = Vec::new();
    for (project, case, args) in CASES {
        let dir = fixtures().join(project);
        let out = Command::new(env!("CARGO_BIN_EXE_se"))
            .args(*args)
            .current_dir(&dir)
            .env_remove("SE_ROOT")
            .output()
            .unwrap();
        let actual = format!(
            "exit: {}\n{}{}",
            out.status.code().unwrap(),
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let path = fixtures().join("../expected").join(project).join(format!("{case}.txt"));
        if update {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, &actual).unwrap();
            continue;
        }
        let expected = std::fs::read_to_string(&path).unwrap_or_default();
        if expected != actual {
            failures.push(format!("{project}/{case}:\n--- expected\n{expected}--- actual\n{actual}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
