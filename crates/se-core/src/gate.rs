//! `se gate`: runs the project's `se/gate` script and stamps its results with
//! the code tree fingerprint (spec 7.6). Only results stamped here count.

use crate::evidence::{self, RESULTS_DIR, STAMP_FILE};
use crate::git;
use crate::plan::Plan;
use crate::runner;
use std::path::Path;
use std::process::Command;

pub const GATE_SCRIPT: &str = "se/gate";
pub const MODES: &[&str] = &["fast", "test", "full"];

pub struct GateRun {
    pub code: i32,
    pub fingerprint: Option<String>,
    pub output: String,
    /// Why results were not stamped, if they were not.
    pub unstamped: Option<String>,
}

/// A red-base gate run (CHG-034, SYR-027): the gate in one mode on a clean
/// export of a tree that is the current tree with a task's owned product files
/// taken from its red-base commit, sandboxed like any gate run (TSK-041). The
/// records it parsed come back for the caller to judge the tests against that
/// code; they are neither stored nor stamped, so they are not evidence: they
/// judged a tree that is not the current code (STR-008).
pub struct RedRun {
    pub output: String,
    pub unstamped: Option<String>,
    pub records: Vec<evidence::Record>,
}

fn bwrap_path() -> Option<std::path::PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|d| d.join("bwrap")).find(|p| p.is_file())
}

/// On Linux the gate needs bubblewrap; elsewhere se warns and relies on detection.
pub fn require_sandbox() -> Result<(), String> {
    if cfg!(target_os = "linux") {
        if bwrap_path().is_none() {
            return Err("bubblewrap (`bwrap`) is not on PATH; install the bubblewrap package".into());
        }
    } else {
        eprintln!("warning: no sandbox on this platform; gate runs rely on tamper detection");
    }
    Ok(())
}

/// The project's declared build output (SEMP `## Build output`), default `target`.
pub fn build_output(root: &Path) -> std::path::PathBuf {
    let declared = Plan::load(root).ok().and_then(|p| {
        p.section("Build output").and_then(|b| {
            b.lines()
                .map(|l| l.trim().trim_start_matches(['-', '*']).trim().trim_matches('`').trim_end_matches('/'))
                .find(|l| !l.is_empty() && !l.starts_with('|') && !l.contains("..") && !l.starts_with('/'))
                .map(str::to_owned)
        })
    });
    root.join(declared.unwrap_or_else(|| "target".into()))
}

/// A byte snapshot of everything code run at gate time must not change: all
/// of `se/` (`se/.runs` included), `.git/config` and `.git/hooks` (SYR-023),
/// minus the paths this run itself changes — se's lock, the results it stamps
/// and, during a session, that session's own run directory (SYR-031).
pub struct Watch {
    root: std::path::PathBuf,
    /// Left out of both snapshots: changes there are neither flagged nor
    /// restored, because code run at gate time did not make them.
    ignore: Vec<std::path::PathBuf>,
    files: std::collections::BTreeMap<std::path::PathBuf, Vec<u8>>,
}

fn collect(
    dir: &Path,
    ignore: &[std::path::PathBuf],
    out: &mut std::collections::BTreeMap<std::path::PathBuf, Vec<u8>>,
) {
    if ignore.iter().any(|i| dir.starts_with(i)) {
        return;
    }
    if dir.is_file() {
        if let Ok(b) = std::fs::read(dir) {
            out.insert(dir.to_path_buf(), b);
        }
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if ignore.iter().any(|i| p.starts_with(i)) {
            continue;
        }
        match e.file_type() {
            Ok(t) if t.is_dir() => collect(&p, ignore, out),
            Ok(_) => {
                if let Ok(b) = std::fs::read(&p) {
                    out.insert(p, b);
                }
            }
            Err(_) => {}
        }
    }
}

impl Watch {
    /// Snapshots `root`, leaving `ignore` and everything under it out: the
    /// watch sees only what code run at gate time could tamper with.
    pub fn take(root: &Path, ignore: &[std::path::PathBuf]) -> Watch {
        let mut files = std::collections::BTreeMap::new();
        for rel in ["se", ".git/config", ".git/hooks"] {
            collect(&root.join(rel), ignore, &mut files);
        }
        Watch { root: root.to_path_buf(), ignore: ignore.to_vec(), files }
    }

    /// Restores the snapshot if anything watched changed; returns whether it did.
    pub fn check_and_restore(&self) -> bool {
        let now = Watch::take(&self.root, &self.ignore);
        if now.files == self.files {
            return false;
        }
        for p in now.files.keys().filter(|p| !self.files.contains_key(*p)) {
            let _ = std::fs::remove_file(p);
        }
        for (p, b) in &self.files {
            if now.files.get(p) != Some(b) {
                if let Some(d) = p.parent() {
                    let _ = std::fs::create_dir_all(d);
                }
                let _ = std::fs::write(p, b);
            }
        }
        true
    }
}

/// se's own gate lock, under `se/.runs` (CHG-040): a directory the core
/// writes and agents never do, and a file that carries no bytes, so neither
/// the watch nor the session tree check counts it. Gates in one project
/// serialise on the kernel's lock on it, so a second gate waits for the
/// first instead of racing it for `se/.results` and the run state.
pub(crate) const GATE_LOCK: &str = "se/.runs/gate.lock";

/// Holds [`GATE_LOCK`] for as long as it lives, so gates in one project run
/// one after the other (SYR-031). The kernel releases the lock when the
/// holder closes the file or exits, so a gate that is killed cannot keep
/// the next one waiting.
struct GateLock(std::fs::File);

impl GateLock {
    fn take(root: &Path) -> Result<GateLock, String> {
        let path = root.join(GATE_LOCK);
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d).map_err(|e| format!("cannot create {}: {e}", d.display()))?;
        }
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .map_err(|e| format!("cannot open {}: {e}", path.display()))?;
        #[cfg(unix)]
        sys::lock_exclusive(&file).map_err(|e| format!("cannot lock {}: {e}", path.display()))?;
        Ok(GateLock(file))
    }
}

impl Drop for GateLock {
    /// Releases the lock; the file close that follows would release it too,
    /// and so would the exit of a process that died holding it.
    fn drop(&mut self) {
        #[cfg(unix)]
        let _ = sys::unlock(&self.0);
        #[cfg(not(unix))]
        let _ = &self.0;
    }
}

/// `flock(2)`, which std does not wrap: an advisory lock on an open file,
/// held by the kernel until the descriptor closes.
#[cfg(unix)]
mod sys {
    use std::ffi::c_int;
    use std::os::fd::AsRawFd;

    const LOCK_EX: c_int = 2;
    const LOCK_UN: c_int = 8;

    unsafe extern "C" {
        fn flock(fd: c_int, operation: c_int) -> c_int;
    }

    /// Blocks until the exclusive lock is held; a signal that interrupts the
    /// wait is retried.
    pub fn lock_exclusive(file: &std::fs::File) -> std::io::Result<()> {
        wait(file, LOCK_EX)
    }

    /// Drops the lock this file holds.
    pub fn unlock(file: &std::fs::File) -> std::io::Result<()> {
        wait(file, LOCK_UN)
    }

    fn wait(file: &std::fs::File, op: c_int) -> std::io::Result<()> {
        loop {
            if unsafe { flock(file.as_raw_fd(), op) } == 0 {
                return Ok(());
            }
            let e = std::io::Error::last_os_error();
            if e.kind() != std::io::ErrorKind::Interrupted {
                return Err(e);
            }
        }
    }
}

/// The paths a gate run in `mode` itself changes (SYR-031): se's lock, the
/// results se stamps for that mode, and — when a session runs the gate —
/// that session's own run directory, which the harness keeps writing to as
/// the gate runs. Only everything else under `se/` is a change code run at
/// gate time could have made, so only that is watched.
fn gate_ignored(root: &Path, watched: Option<&str>, mode: &str) -> Vec<std::path::PathBuf> {
    let mut ignore = vec![root.join(GATE_LOCK), root.join(RESULTS_DIR).join(mode)];
    if let Some(run_id) = watched {
        ignore.push(root.join(runner::RUNS_DIR).join(run_id));
    }
    ignore
}

/// The command that runs `se/gate` with `args`: sandboxed on Linux (read-only
/// project, writable `target/` and `results`, private /tmp, no network).
pub fn sandboxed(root: &Path, args: &[&std::ffi::OsStr], results: Option<&Path>) -> Result<Command, String> {
    let script = root.join(GATE_SCRIPT);
    if !cfg!(target_os = "linux") {
        let mut c = Command::new(&script);
        c.args(args).current_dir(root);
        return Ok(c);
    }
    let bwrap = bwrap_path().ok_or("bubblewrap (`bwrap`) is not on PATH; install the bubblewrap package")?;
    let target = build_output(root);
    std::fs::create_dir_all(&target).map_err(|e| format!("cannot create {}: {e}", target.display()))?;
    let mut c = Command::new(bwrap);
    c.args(["--unshare-all", "--die-with-parent", "--ro-bind", "/", "/", "--dev", "/dev", "--proc", "/proc"])
        .args(["--tmpfs", "/tmp"])
        .arg("--ro-bind")
        .arg(root)
        .arg(root)
        .arg("--bind")
        .arg(&target)
        .arg(&target);
    if let Some(r) = results {
        c.arg("--bind").arg(r).arg(r);
    }
    c.arg("--chdir").arg(root).arg("--").arg(&script).args(args).current_dir(root);
    Ok(c)
}

pub fn run(root: &Path, mode: &str) -> Result<GateRun, String> {
    run_in(root, mode, false)
}

/// Runs the gate on a clean export of the current tree, outside the project,
/// with an empty build output; results are stamped only if the project's code
/// is unchanged afterwards.
pub fn run_clean(root: &Path, mode: &str) -> Result<GateRun, String> {
    run_in(root, mode, true)
}

/// Runs the gate in `mode` on a clean export of `tree`, the current tree with
/// a task's owned product files taken from its red-base commit (see
/// [`RedRun`]). Sandbox and tamper detection are those of any gate run.
pub fn run_red(root: &Path, mode: &str, tree: &str) -> Result<RedRun, String> {
    if !MODES.contains(&mode) {
        return Err(format!("unknown gate mode '{mode}'; use one of {}", MODES.join(", ")));
    }
    if !root.join(GATE_SCRIPT).is_file() {
        return Err(format!("{GATE_SCRIPT} does not exist; create it with fast, test and full modes (spec 7.6)"));
    }
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let results = std::env::temp_dir().join(format!("se-results-{}-{nanos}", std::process::id()));
    let dir = std::env::temp_dir().join(format!("se-red-{}-{nanos}", std::process::id()));
    let r = red_in(root, mode, tree, &dir, &results);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&results);
    r
}

fn red_in(root: &Path, mode: &str, tree: &str, dir: &Path, results: &Path) -> Result<RedRun, String> {
    std::fs::create_dir(results).map_err(|e| format!("cannot create {}: {e}", results.display()))?;
    let before = git::fingerprint(root)?;
    git::export(root, tree, dir)?;
    // Nothing may change the project while the gate judges its tests, `se/`
    // included (CHG-030), even though the gate runs on a copy of it. What
    // this run itself changes is not gate-time tampering (SYR-031).
    let watched = runner::gate_watch(root, mode);
    let watch = Watch::take(root, &gate_ignored(root, watched.as_ref().map(|w| w.0.as_str()), mode));
    let out = sandboxed(dir, &[mode.as_ref()], Some(results))
        .and_then(|mut c| c.env("SE_RESULTS", results).output().map_err(|e| format!("cannot run {GATE_SCRIPT}: {e}")));
    let out = match out {
        Ok(o) => o,
        Err(e) => {
            let _ = watch.check_and_restore();
            return Err(e);
        }
    };
    let tampered = watch.check_and_restore();
    let after = git::fingerprint(root)?;
    let mut output = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    let unstamped = if tampered {
        Some("the gate changed se/ or git configuration; restored, and results are not evidence".to_owned())
    } else if before != after {
        Some("the code tree changed while the gate ran; results are not evidence".to_owned())
    } else if cfg!(target_os = "linux") && output.contains("Read-only file system") {
        Some("the gate tried to write outside its build output and was blocked; results are not evidence".to_owned())
    } else {
        None
    };
    // Parsed here, never stored: the records judged a tree that is not the
    // current code, so they carry no fingerprint and are not evidence.
    let plan = Plan::load(root).unwrap_or_else(|_| Plan::parse(""));
    let parsed = evidence::ingest(root, &plan, results, None);
    for p in &parsed.problems {
        output.push_str(&format!("evidence: {p}\n"));
    }
    runner::note_gate_tamper(root, watched, mode, tampered)?;
    Ok(RedRun { output, unstamped, records: parsed.records })
}

/// Removes its paths when dropped.
struct Cleanup(Vec<std::path::PathBuf>);

impl Drop for Cleanup {
    fn drop(&mut self) {
        for p in &self.0 {
            let _ = std::fs::remove_dir_all(p);
        }
    }
}

/// Exports the current tree (without `se/.runs` and `se/.results`) into `dir`
/// and removes the declared build output from it, so a tracked or symlinked
/// target cannot seed the copy. Returns the fingerprint of the exported tree
/// itself. Removes `dir` on failure.
fn clean_copy(root: &Path, dir: &Path) -> Result<String, String> {
    let r = git::snapshot(root, &["se/.runs", "se/.results"]).and_then(|tree| {
        let fp = git::tree_fingerprint(root, &tree)?;
        git::export(root, &tree, dir)?;
        if let Ok(rel) = build_output(root).strip_prefix(root) {
            let t = dir.join(rel);
            match std::fs::symlink_metadata(&t) {
                Ok(m) if m.is_dir() => std::fs::remove_dir_all(&t).map_err(|e| e.to_string())?,
                Ok(_) => std::fs::remove_file(&t).map_err(|e| e.to_string())?,
                Err(_) => {}
            }
        }
        Ok(fp)
    });
    if r.is_err() {
        let _ = std::fs::remove_dir_all(dir);
    }
    r
}

/// Runs `se/gate mutate` with `args` on a clean copy of the current tree.
pub fn run_mutate(root: &Path, args: &[&std::ffi::OsStr]) -> Result<std::process::Output, String> {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!("se-clean-{}-{nanos}", std::process::id()));
    let _guard = Cleanup(vec![dir.clone()]);
    // One mutation run at a time per project, like any gate (CHG-040): a
    // gate that is already running finishes before this copy is made.
    let _lock = GateLock::take(root)?;
    clean_copy(root, &dir)?;
    let out = sandboxed(&dir, args, None)?.output().map_err(|e| format!("cannot run {GATE_SCRIPT}: {e}"))?;
    // What the run left in its build output is handed back to the project's.
    if let Ok(rel) = build_output(root).strip_prefix(root) {
        copy_files(&dir.join(rel), &build_output(root));
    }
    Ok(out)
}

fn copy_files(from: &Path, to: &Path) {
    let Ok(rd) = std::fs::read_dir(from) else { return };
    let _ = std::fs::create_dir_all(to);
    for e in rd.flatten() {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        match e.file_type() {
            Ok(t) if t.is_dir() => copy_files(&src, &dst),
            Ok(t) if t.is_file() => {
                let _ = std::fs::copy(&src, &dst);
            }
            _ => {}
        }
    }
}

fn run_in(root: &Path, mode: &str, clean: bool) -> Result<GateRun, String> {
    if !MODES.contains(&mode) {
        return Err(format!("unknown gate mode '{mode}'; use one of {}", MODES.join(", ")));
    }
    let script = root.join(GATE_SCRIPT);
    if !script.is_file() {
        return Err(format!("{GATE_SCRIPT} does not exist; create it with fast, test and full modes (spec 7.6)"));
    }
    // One gate at a time per project (CHG-040): a second gate waits here
    // until this one has stamped its results, instead of racing it for them.
    let _lock = GateLock::take(root)?;
    let kept = root.join(RESULTS_DIR).join(mode);
    if kept.exists() {
        std::fs::remove_dir_all(&kept).map_err(|e| format!("cannot clear {}: {e}", kept.display()))?;
    }
    std::fs::create_dir_all(&kept).map_err(|e| e.to_string())?;
    // A fresh directory outside the project, owned by this call.
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let results = std::env::temp_dir().join(format!("se-results-{}-{nanos}", std::process::id()));
    std::fs::create_dir(&results).map_err(|e| format!("cannot create {}: {e}", results.display()))?;
    let copy_dir = std::env::temp_dir().join(format!("se-clean-{}-{nanos}", std::process::id()));
    // Removes both directories on every exit, error paths included.
    let _guard = Cleanup(vec![results.clone(), copy_dir.clone()]);
    let (before, copy) = if clean {
        let fp = clean_copy(root, &copy_dir)?;
        (fp, Some(copy_dir))
    } else {
        (git::fingerprint(root)?, None)
    };
    let exec = copy.as_deref().unwrap_or(root);
    // While a session runs the gate, watch the whole tree, `se/` included
    // (CHG-030): nothing may change then, and the session that changed
    // anything is failed by `report` as tampering. What this run itself
    // changes — the session's own run directory, this mode's results, se's
    // lock — is not gate-time code tampering, so the watch leaves it out
    // (SYR-031).
    let watched = runner::gate_watch(root, mode);
    let watch = Watch::take(root, &gate_ignored(root, watched.as_ref().map(|w| w.0.as_str()), mode));
    let out = sandboxed(exec, &[mode.as_ref()], Some(&results))
        .and_then(|mut c| c.env("SE_RESULTS", &results).output().map_err(|e| format!("cannot run {GATE_SCRIPT}: {e}")));
    if let Some(d) = &copy {
        let _ = std::fs::remove_dir_all(d);
    }
    let tampered = watch.check_and_restore();
    let out = out?;
    let after = git::fingerprint(root)?;
    let mut output = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    let code = out.status.code().unwrap_or(-1);
    let unstamped = if tampered {
        Some("the gate changed se/ or git configuration; restored, and results are not evidence".to_owned())
    } else if before != after {
        Some("the code tree changed while the gate ran; results are not evidence".to_owned())
    } else if cfg!(target_os = "linux") && output.contains("Read-only file system") {
        Some("the gate tried to write outside its build output and was blocked; results are not evidence".to_owned())
    } else {
        None
    };
    // Parse inside this call, from the directory se owns, then discard it.
    let plan = Plan::load(root).unwrap_or_else(|_| Plan::parse(""));
    let stamp = unstamped.is_none().then_some(before.as_str());
    let parsed = evidence::ingest(root, &plan, &results, stamp);
    for p in &parsed.problems {
        output.push_str(&format!("evidence: {p}\n"));
    }
    evidence::store(root, mode, &parsed.records)?;
    if let Ok(rd) = std::fs::read_dir(&results) {
        for e in rd.flatten().filter(|e| e.path().is_file()) {
            let name = e.file_name();
            if name != evidence::RECORDS_FILE && name != STAMP_FILE {
                let _ = std::fs::copy(e.path(), kept.join(&name));
            }
        }
    }
    let _ = std::fs::remove_dir_all(&results);
    if unstamped.is_none() {
        std::fs::write(kept.join(STAMP_FILE), format!("{before}\n")).map_err(|e| e.to_string())?;
    }
    runner::note_gate_tamper(root, watched, mode, tampered)?;
    Ok(GateRun { code, fingerprint: unstamped.is_none().then_some(before), output, unstamped })
}
