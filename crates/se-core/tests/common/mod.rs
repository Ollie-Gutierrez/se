//! Shared guard for integration tests: a scratch project directory the test
//! owns and removes when it ends, pass or fail (DR-007 / CHG-028).
//!
//! The se-cli tests carry the same guard in `crates/se-cli/tests/common`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

/// Owns a fresh unique directory under the environment temporary directory.
///
/// DR-007: tests remove every temporary project they create, so the guard
/// removes its directory when it is dropped, pass or fail.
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

impl Drop for TempProject {
    /// Removes the directory the guard owns: the test ends, pass or fail.
    fn drop(&mut self) {
        if let Err(e) = std::fs::remove_dir_all(&self.path) {
            eprintln!("cannot remove {}: {e}", self.path.display());
        }
    }
}
