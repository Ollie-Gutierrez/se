//! All git access goes through this module (spec 7.3).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn git(root: &Path, args: &[&str]) -> Result<Output, String> {
    Command::new("git").args(args).current_dir(root).output().map_err(|e| format!("cannot run git: {e}"))
}

fn ok_stdout(o: Output, what: &str) -> Result<String, String> {
    if o.status.success() {
        Ok(String::from_utf8_lossy(&o.stdout).trim().to_owned())
    } else {
        Err(format!("{what} failed: {}", String::from_utf8_lossy(&o.stderr).trim()))
    }
}

/// Tree hash of every tracked and untracked-but-not-ignored file under `root`,
/// minus `excludes`, built in a throwaway index so the real index is untouched.
/// The objects are written, so trees can later be diffed and restored from.
pub fn snapshot(root: &Path, excludes: &[&str]) -> Result<String, String> {
    let index = std::env::temp_dir().join(format!(
        "se-index-{}-{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())
    ));
    let run = |args: &[String]| {
        Command::new("git")
            .args(args)
            .current_dir(root)
            .env("GIT_INDEX_FILE", &index)
            .output()
            .map_err(|e| format!("cannot run git: {e}"))
    };
    // Excluded paths are dropped from the temporary index after adding, since
    // `:(exclude)` on an ignored path makes `git add` fail.
    let mut rm: Vec<String> = ["rm", "-r", "-q", "--cached", "--ignore-unmatch", "--"].map(String::from).to_vec();
    rm.extend(excludes.iter().map(|e| e.to_string()));
    let tree = run(&["add".into(), "-A".into(), "--".into(), ".".into()])
        .and_then(|o| ok_stdout(o, "git add"))
        .and_then(
            |_| if excludes.is_empty() { Ok(String::new()) } else { run(&rm).and_then(|o| ok_stdout(o, "git rm")) },
        )
        .and_then(|_| run(&["write-tree".into()]));
    let _ = std::fs::remove_file(&index);
    ok_stdout(tree?, "git write-tree")
}

/// Content fingerprint of the code tree (everything outside `se/`). Evidence
/// only counts against this fingerprint.
pub fn fingerprint(root: &Path) -> Result<String, String> {
    snapshot(root, &["se"])
}

/// `git hash-object --stdin` of `content`.
fn hash_stdin(root: &Path, content: &str) -> Result<String, String> {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new("git")
        .args(["hash-object", "--stdin"])
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot run git: {e}"))?;
    {
        let mut stdin = child.stdin.take().expect("stdin is piped");
        stdin.write_all(content.as_bytes()).map_err(|e| format!("cannot write to git: {e}"))?;
    }
    ok_stdout(child.wait_with_output().map_err(|e| format!("cannot run git: {e}"))?, "git hash-object")
}

/// The files matching `patterns`, paths relative to `root` and `se/` files
/// included, sorted and deduped, counting only what is a file: the expansion
/// behind [`scoped_fingerprint`], shared with the `inspects:` check so a
/// pattern naming only a directory or a name that is no file matches no file.
pub fn scoped_files(root: &Path, patterns: &[&str]) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = patterns.iter().flat_map(|g| crate::glob::expand(root, g)).collect();
    files.sort();
    files.dedup();
    files.retain(|f| root.join(f).is_file());
    files
}

/// Content fingerprint of only the files matching `patterns`, paths relative
/// to `root` and `se/` files included: a hash over the sorted path and blob
/// pairs of the matching files. Unlike [`fingerprint`], a record signed for
/// an item naming `inspects:` patterns is judged against this.
pub fn scoped_fingerprint(root: &Path, patterns: &[&str]) -> Result<String, String> {
    let files = scoped_files(root, patterns);
    let paths: Vec<String> = files.iter().map(|p| p.display().to_string()).collect();
    let blobs = if paths.is_empty() {
        String::new()
    } else {
        ok_stdout(git(root, &with_paths(&["hash-object", "--"], &paths))?, "git hash-object")?
    };
    let pairs: String = files.iter().zip(blobs.lines()).map(|(p, b)| format!("{} {}\n", p.display(), b)).collect();
    hash_stdin(root, &format!("se scope\n{pairs}"))
}

/// Paths that differ between two trees.
pub fn changed(root: &Path, a: &str, b: &str) -> Result<Vec<PathBuf>, String> {
    let out = ok_stdout(git(root, &["diff-tree", "-r", "--name-only", "-z", "--no-renames", a, b])?, "git diff-tree")?;
    Ok(out.split('\0').filter(|s| !s.is_empty()).map(PathBuf::from).collect())
}

/// Puts `path` back to its content in `tree`, or deletes it if `tree` lacks it.
pub fn restore(root: &Path, tree: &str, path: &Path) -> Result<(), String> {
    let spec = format!("{tree}:{}", path.display());
    let blob = git(root, &["cat-file", "blob", &spec])?;
    let full = root.join(path);
    if blob.status.success() {
        if let Some(d) = full.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        std::fs::write(&full, blob.stdout).map_err(|e| e.to_string())
    } else {
        match std::fs::remove_file(&full) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        }
    }
}

/// Blob hash of a file's current content; None if it does not exist.
pub fn blob_hash(root: &Path, path: &Path) -> Option<String> {
    if !root.join(path).is_file() {
        return None;
    }
    ok_stdout(git(root, &["hash-object", "--", &path.display().to_string()]).ok()?, "git hash-object").ok()
}

fn with_paths<'a>(head: &[&'a str], paths: &'a [String]) -> Vec<&'a str> {
    head.iter().copied().chain(paths.iter().map(String::as_str)).collect()
}

/// Commits exactly `paths` (additions, changes and deletions) with `msg`.
/// Returns None when they have no changes.
pub fn commit(root: &Path, paths: &[PathBuf], msg: &str) -> Result<Option<String>, String> {
    if paths.is_empty() {
        return Ok(None);
    }
    let ps: Vec<String> = paths
        .iter()
        .filter(|p| root.join(p).exists() || is_tracked(root, p))
        .map(|p| p.display().to_string())
        .collect();
    if ps.is_empty() {
        return Ok(None);
    }
    ok_stdout(git(root, &with_paths(&["add", "-A", "--"], &ps))?, "git add")?;
    if git(root, &with_paths(&["diff", "--cached", "--quiet", "--"], &ps))?.status.success() {
        return Ok(None);
    }
    ok_stdout(git(root, &with_paths(&["commit", "-q", "-m", msg, "--"], &ps))?, "git commit")?;
    ok_stdout(git(root, &["rev-parse", "HEAD"])?, "git rev-parse").map(Some)
}

/// `git config user.name`, if set.
pub fn user_name(root: &Path) -> Option<String> {
    let name = ok_stdout(git(root, &["config", "user.name"]).ok()?, "git config").ok()?;
    (!name.is_empty()).then_some(name)
}

/// Content of `path` at `rev`.
pub fn show(root: &Path, rev: &str, path: &Path) -> Option<String> {
    let o = git(root, &["show", &format!("{rev}:{}", path.display())]).ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

/// Files under `dir` at `rev`.
pub fn files_at(root: &Path, rev: &str, dir: &str) -> Vec<PathBuf> {
    git(root, &["ls-tree", "-r", "--name-only", "-z", rev, "--", dir]).ok().filter(|o| o.status.success()).map_or_else(
        Vec::new,
        |o| {
            o.stdout
                .split(|b| *b == 0)
                .filter(|s| !s.is_empty())
                .map(|s| PathBuf::from(String::from_utf8_lossy(s).into_owned()))
                .collect()
        },
    )
}

/// Newest baseline tag (`se/*`) by tag date, ties by name; only when git's top level is `root`.
pub fn latest_baseline(root: &Path) -> Option<String> {
    let top = ok_stdout(git(root, &["rev-parse", "--show-toplevel"]).ok()?, "git rev-parse").ok()?;
    if std::fs::canonicalize(top).ok()? != std::fs::canonicalize(root).ok()? {
        return None;
    }
    let args = ["for-each-ref", "--sort=-refname", "--sort=-creatordate", "--format=%(refname:short)", "--count=1"];
    let newest = ok_stdout(git(root, &[&args[..], &["refs/tags/se/"]].concat()).ok()?, "git for-each-ref").ok()?;
    (!newest.is_empty()).then_some(newest)
}

/// One commit found by [`log_since`]: its hash, its first parent and its
/// subject line.
pub struct Commit {
    pub hash: String,
    pub parent: String,
    pub subject: String,
}

/// The log walk `base..HEAD`: the commits reachable from HEAD and not from
/// `base`, oldest first. History holds the commits a repository made and the
/// ones a fresh clone checked out or a fast-forward pull brought alike,
/// where the reflog holds only those made in the repository it belongs to.
pub fn log_since(root: &Path, base: &str) -> Result<Vec<Commit>, String> {
    let out = ok_stdout(git(root, &["log", "--format=%H%x1f%P%x1f%s%x00", &format!("{base}..HEAD")])?, "git log")?;
    let mut commits: Vec<Commit> = out
        .split('\0')
        .map(str::trim)
        .filter(|r| !r.is_empty())
        .filter_map(|r| {
            let mut f = r.splitn(3, '\u{1f}');
            Some(Commit {
                hash: f.next()?.to_owned(),
                // A merge's parents come space-separated; its first parent is
                // the commit the merge started from.
                parent: f.next()?.split_whitespace().next().unwrap_or_default().to_owned(),
                subject: f.next()?.to_owned(),
            })
        })
        .collect();
    commits.reverse();
    Ok(commits)
}

/// Whether git tracks `path` (relative to `root`).
pub fn is_tracked(root: &Path, path: &Path) -> bool {
    let rel = path.to_string_lossy();
    git(root, &["ls-files", "--error-unmatch", "--", &rel]).is_ok_and(|o| o.status.success())
}

/// Tracked and untracked-but-not-ignored files, relative to `root`. None outside a git repo.
pub fn ls_files(root: &Path) -> Option<Vec<PathBuf>> {
    let out = git(root, &["ls-files", "-z", "--cached", "--others", "--exclude-standard"]).ok()?;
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
