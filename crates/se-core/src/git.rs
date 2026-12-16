//! All git access goes through this module (spec 7.3).

use std::path::{Path, PathBuf};
use std::process::Command;

/// Content fingerprint of the code tree: a git tree hash of every tracked and
/// untracked-but-not-ignored file outside `se/`, built in a throwaway index so
/// the real index is untouched. Evidence only counts against this fingerprint.
pub fn fingerprint(root: &Path) -> Result<String, String> {
    let index = std::env::temp_dir().join(format!(
        "se-index-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    let git = |args: &[&str]| {
        Command::new("git")
            .args(args)
            .current_dir(root)
            .env("GIT_INDEX_FILE", &index)
            .output()
            .map_err(|e| format!("cannot run git: {e}"))
    };
    let tree = git(&["add", "-A", "--", ".", ":(exclude)se"]).and_then(|o| {
        if o.status.success() {
            git(&["write-tree"])
        } else {
            Err(String::from_utf8_lossy(&o.stderr).trim().to_owned())
        }
    });
    let _ = std::fs::remove_file(&index);
    let out = tree?;
    if !out.status.success() {
        return Err(format!(
            "git write-tree failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// `git config user.name`, if set.
pub fn user_name(root: &Path) -> Option<String> {
    let out = Command::new("git")
        .args(["config", "user.name"])
        .current_dir(root)
        .output()
        .ok()?;
    let name = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    (out.status.success() && !name.is_empty()).then_some(name)
}

/// Tracked and untracked-but-not-ignored files, relative to `root`. None outside a git repo.
pub fn ls_files(root: &Path) -> Option<Vec<PathBuf>> {
    let out = Command::new("git")
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ])
        .current_dir(root)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let mut files: Vec<PathBuf> = out
        .stdout
        .split(|b| *b == 0)
        .filter(|s| !s.is_empty())
        .map(|s| PathBuf::from(String::from_utf8_lossy(s).into_owned()))
        .filter(|p| root.join(p).is_file())
        .collect();
    files.sort();
    files.dedup();
    Some(files)
}
