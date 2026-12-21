//! Shared helpers for se-cli integration tests.
//!
//! STUB for DR-007 / CHG-028: this module scaffolds the guard API the tests
//! expect. The implementer must complete it: a `Drop` impl that removes the
//! owned directory, so every test cleans up its temporary project whether it
//! passes or panics, and then convert the test files to use the guard.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

/// Owns a fresh unique directory under the environment temporary directory.
///
/// STUB: `new` and `path` exist, but the `Drop` impl that removes the
/// directory (DR-007: tests remove every temporary project they create) is
/// deliberately missing; the implementer must add it.
pub struct TempProject {
    path: PathBuf,
}

impl TempProject {
    /// Creates a fresh unique directory.
    #[allow(clippy::new_without_default)] // a guard is never a "default"; `new` reads better
    pub fn new() -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("unix clock").as_nanos();
        let path = std::env::temp_dir().join(format!("se-test-{}-{stamp}-{id}", std::process::id()));
        std::fs::create_dir_all(&path).expect("unique test directory");
        Self { path }
    }

    /// Path of the directory the guard owns.
    pub fn path(&self) -> &Path {
        &self.path
    }
}
