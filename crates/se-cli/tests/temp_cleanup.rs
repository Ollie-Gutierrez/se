//! DR-007: tests remove every temporary project they create.
//!
//! Tests build projects only through the shared guard in `tests/common`,
//! which removes its directory when the test ends, pass or fail.
#![allow(non_snake_case)]

mod common;

use std::fs;
use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};

use common::TempProject;

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("read directory").flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

#[test]
fn test_DR_007_no_test_file_calls_the_temporary_directory_helper_directly() {
    let crates_dir = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("workspace crates directory");
    assert!(crates_dir.is_dir(), "missing {}", crates_dir.display());
    let mut crate_dirs: Vec<PathBuf> = fs::read_dir(crates_dir).expect("read").flatten().map(|e| e.path()).collect();
    crate_dirs.sort();

    // The needle is assembled at runtime so this file does not contain the
    // literal it scans for and does not flag itself.
    let needle = ["temp", "dir"].join("_");

    let mut offenders = Vec::new();
    for crate_dir in &crate_dirs {
        if !crate_dir.is_dir() {
            continue;
        }
        let tests_dir = crate_dir.join("tests");
        if !tests_dir.is_dir() {
            continue;
        }
        let mut files = Vec::new();
        collect_rs_files(&tests_dir, &mut files);
        files.sort();
        for file in files {
            let relative = file.strip_prefix(&tests_dir).expect("under tests");
            if relative.starts_with("common") {
                continue; // the shared guard module may use the helper.
            }
            let source = fs::read_to_string(&file).expect("read test source");
            if source.contains(needle.as_str()) {
                offenders.push(file.display().to_string());
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "DR-007: test files must build temporary projects through the shared guard in tests/common; these files use the environment's temporary-directory helper directly:\n  {}",
        offenders.join("\n  ")
    );
}

#[test]
fn test_DR_007_guard_removes_its_directory_on_drop() {
    let first = TempProject::new();
    let second = TempProject::new();
    assert_ne!(first.path(), second.path(), "each guard must own a fresh unique directory");
    let path = first.path().to_path_buf();
    assert!(path.is_dir(), "guard must create its directory at {}", path.display());
    drop(first);
    assert!(!path.exists(), "guard must remove its directory when dropped: {}", path.display());
}

#[test]
fn test_DR_007_guard_removes_its_directory_when_the_test_panics() {
    let mut captured: Option<PathBuf> = None;
    let result = std::panic::catch_unwind(AssertUnwindSafe(|| {
        let guard = TempProject::new();
        captured = Some(guard.path().to_path_buf());
        panic!("simulated failing test");
    }));
    assert!(result.is_err(), "the inner test must panic");
    let path = captured.expect("captured the panicking test's directory");
    assert!(!path.exists(), "guard must remove its directory even when the test panics: {}", path.display());
}
