//! `se gate`: runs the project's `se/gate` script and stamps its results with
//! the code tree fingerprint (spec 7.6). Only results stamped here count.
//! Mode `full` is se's composition of the script's fast and test modes
//! (SYR-032): the script's own `full` mode is never run.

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
/// taken from its red-base commit, sandboxed like any gate run (TSK-041); its
/// build output is removed from the copy like any other's (CHG-049), so no
/// leftover under it can colour the base verdicts. The records it parsed come
/// back for the caller to judge the tests against that code; they are neither
/// stored nor stamped, so they are not evidence: they judged a tree that is
/// not the current code (STR-008).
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

/// The declared build output as a path relative to the project root, when the
/// declaration lands inside the project.
fn output_rel(root: &Path) -> Option<std::path::PathBuf> {
    build_output(root).strip_prefix(root).ok().map(|r| r.to_path_buf())
}

/// CHG-049 (SYR-023): a declared build output whose path, at any component, is
/// a symlink at `base` — the project itself or an exported copy of it — is
/// refused, naming it, before anything behind the link could be deleted,
/// created or written. An output that does not exist yet is fine.
fn refuse_output_link(base: &Path, rel: &Path) -> Result<(), String> {
    let mut at = std::path::PathBuf::new();
    for c in rel.components() {
        at.push(c);
        if std::fs::symlink_metadata(base.join(&at)).is_ok_and(|m| m.is_symlink()) {
            return Err(format!(
                "the declared build output {} is a symlink at {}; a resolved path outside the project must not receive files",
                rel.display(),
                at.display()
            ));
        }
    }
    Ok(())
}

/// Refuses the project's declared build output when any component of its path
/// is a symlink in the project, before any gate, red-base or mutation run
/// could touch what the link names.
fn check_output(root: &Path) -> Result<(), String> {
    match output_rel(root) {
        Some(rel) => refuse_output_link(root, &rel),
        None => Ok(()),
    }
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

    /// For a gate outside any session: restores only what is outside `se/`
    /// (git configuration) and leaves `se/` untouched. Returns whether
    /// anything was restored and the `se/` files that changed.
    pub fn check_keep_se(&self) -> (bool, Vec<String>) {
        let now = Watch::take(&self.root, &self.ignore);
        let se = self.root.join("se");
        let mut named: Vec<String> = Vec::new();
        let mut restored = false;
        let mut paths: Vec<&std::path::PathBuf> = self.files.keys().chain(now.files.keys()).collect();
        paths.sort();
        paths.dedup();
        for p in paths {
            let (a, b) = (self.files.get(p), now.files.get(p));
            if a == b {
                continue;
            }
            if p.starts_with(&se) {
                named.push(p.strip_prefix(&self.root).unwrap_or(p).display().to_string());
                continue;
            }
            restored = true;
            match a {
                Some(bytes) => {
                    if let Some(d) = p.parent() {
                        let _ = std::fs::create_dir_all(d);
                    }
                    let _ = std::fs::write(p, bytes);
                }
                None => {
                    let _ = std::fs::remove_file(p);
                }
            }
        }
        (restored, named)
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
struct GateLock(Option<std::fs::File>);

thread_local! {
    /// How many [`GateLock`]s this thread holds: `report` and `step` run
    /// gates under their own lock, which must not wait on itself.
    static HELD: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Runs `f` holding the gate lock, so se's own writes to `se/` and a running
/// gate exclude each other. Re-entrant on one thread.
pub(crate) fn locked<T>(root: &Path, f: impl FnOnce() -> T) -> Result<T, String> {
    let _lock = GateLock::take(root)?;
    Ok(f())
}

/// Whether the gate now running judges a session's work: a session started it,
/// or `report` runs it under its own lock. Such a gate is held to the strict
/// watch; only an owner's gate outside any session leaves `se/` as it finds it
/// (SYR-034). Call it while holding the gate's own lock.
fn judges_session(watched: bool) -> bool {
    watched || HELD.with(|h| h.get()) > 1
}

impl GateLock {
    fn take(root: &Path) -> Result<GateLock, String> {
        if HELD.with(|h| h.get()) > 0 {
            HELD.with(|h| h.set(h.get() + 1));
            return Ok(GateLock(None));
        }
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
        HELD.with(|h| h.set(1));
        Ok(GateLock(Some(file)))
    }
}

impl Drop for GateLock {
    /// Releases the lock; the file close that follows would release it too,
    /// and so would the exit of a process that died holding it.
    fn drop(&mut self) {
        HELD.with(|h| h.set(h.get().saturating_sub(1)));
        if let Some(f) = &self.0 {
            #[cfg(unix)]
            let _ = sys::unlock(f);
            #[cfg(not(unix))]
            let _ = f;
        }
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
/// the gate runs. One list for the watch here and the session tree check in
/// runner (CHG-041), so the two always leave the same paths out: only
/// everything else under `se/` is a change code run at gate time could have
/// made, so only that is watched.
pub(crate) fn gate_excluded(run_id: Option<&str>, mode: &str) -> Vec<String> {
    let mut out = vec![GATE_LOCK.to_owned(), format!("{RESULTS_DIR}/{mode}")];
    if let Some(run_id) = run_id {
        out.push(format!("{}/{run_id}", runner::RUNS_DIR));
    }
    out
}

/// [`gate_excluded`] as the absolute paths the watch leaves out of both its
/// snapshots.
fn gate_ignored(root: &Path, watched: Option<&str>, mode: &str) -> Vec<std::path::PathBuf> {
    let mut out: Vec<std::path::PathBuf> = gate_excluded(watched, mode).iter().map(|p| root.join(p)).collect();
    // Outside any session, se's run state is written only under the gate
    // lock, and a live session's harness keeps writing its transcript there.
    if !judges_session(watched.is_some()) {
        out.push(root.join(runner::RUNS_DIR));
    }
    out
}

/// The command that runs `se/gate` with `args`: sandboxed on Linux (read-only
/// project, writable `target/` and `results`, private /tmp, no network).
pub fn sandboxed(root: &Path, args: &[&std::ffi::OsStr], results: Option<&Path>) -> Result<Command, String> {
    sandboxed_with(root, args, results, None)
}

/// As [`sandboxed`], with `project` also visible read-only: a gate run on an
/// export elsewhere cannot write the project unseen, even under /tmp.
fn sandboxed_with(
    root: &Path,
    args: &[&std::ffi::OsStr],
    results: Option<&Path>,
    project: Option<&Path>,
) -> Result<Command, String> {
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
        .args(["--tmpfs", "/tmp"]);
    if let Some(p) = project {
        c.arg("--ro-bind").arg(p).arg(p);
    }
    c.arg("--ro-bind").arg(root).arg(root).arg("--bind").arg(&target).arg(&target);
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
    if script_modes(mode).len() != 1 || !MODES.contains(&mode) {
        return Err(format!("a red-base gate run takes one plain mode, not '{mode}'"));
    }
    if !root.join(GATE_SCRIPT).is_file() {
        return Err(format!("{GATE_SCRIPT} does not exist; create it with fast, test and full modes (spec 7.6)"));
    }
    // Nothing behind a symlinked build output may be deleted, created or
    // written, so it is refused before this run makes or exports any copy
    // (CHG-049, SYR-023).
    check_output(root)?;
    // One gate at a time per project (CHG-040): a gate started beside this
    // run waits for it to finish instead of racing it for `se/.results`, so
    // neither watches the other's stamped results as tampering.
    let _lock = GateLock::take(root)?;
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
    // The exported copy is as clean as any other: its build output is removed,
    // so a tracked, unignored marker under it cannot make a test red or green
    // at the base (SYR-027), and refused first when it is a symlink, so
    // nothing behind the link is deleted (CHG-049, SYR-023).
    clear_output(root, dir)?;
    // Nothing may change the project while the gate judges its tests, `se/`
    // included (CHG-030), even though the gate runs on a copy of it. What
    // this run itself changes is not gate-time tampering (SYR-031).
    let watched = runner::gate_watch(root, mode);
    let watch = Watch::take(root, &gate_ignored(root, watched.as_ref().map(|w| w.0.as_str()), mode));
    let out = sandboxed_with(dir, &[mode.as_ref()], Some(results), Some(root))
        .and_then(|mut c| c.env("SE_RESULTS", results).output().map_err(|e| format!("cannot run {GATE_SCRIPT}: {e}")));
    let out = match out {
        Ok(o) => o,
        Err(e) => {
            if judges_session(watched.is_some()) {
                let _ = watch.check_and_restore();
            }
            return Err(e);
        }
    };
    let (tampered, kept_se) =
        if judges_session(watched.is_some()) { (watch.check_and_restore(), Vec::new()) } else { watch.check_keep_se() };
    let after = git::fingerprint(root)?;
    let mut output = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    let unstamped = if tampered && !kept_se.is_empty() {
        Some(format!(
            "git configuration changed while the gate ran and was restored; se/ changed too, kept as is: {}; results are not evidence",
            kept_se.join(", ")
        ))
    } else if tampered {
        Some("the gate changed se/ or git configuration; restored, and results are not evidence".to_owned())
    } else if !kept_se.is_empty() {
        Some(format!("se/ changed while the gate ran, kept as is: {}; results are not evidence", kept_se.join(", ")))
    } else if before != after {
        Some("the code tree changed while the gate ran; results are not evidence".to_owned())
    } else if cfg!(target_os = "linux") && output.contains("Read-only file system") {
        Some("the gate tried to write outside its build output and was blocked; results are not evidence".to_owned())
    } else {
        None
    };
    // Parsed here, never stored: the records judged a tree that is not the
    // current code, so they carry no fingerprint and are not evidence.
    // An unstamped run's results are not evidence: no adapter command runs.
    let records = if unstamped.is_some() {
        Vec::new()
    } else {
        let plan = Plan::load(root).unwrap_or_else(|_| Plan::parse(""));
        let parsed = evidence::ingest(root, &plan, results, None);
        for p in &parsed.problems {
            output.push_str(&format!("evidence: {p}\n"));
        }
        parsed.records
    };
    runner::note_gate_tamper(root, watched, mode, tampered)?;
    Ok(RedRun { output, unstamped, records })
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
/// target cannot seed the copy ([`clear_output`], shared with the red-base
/// copy). Returns the fingerprint of the exported tree itself. Removes `dir`
/// on failure.
fn clean_copy(root: &Path, dir: &Path) -> Result<String, String> {
    let r = git::snapshot(root, runner::SNAP_EXCLUDES).and_then(|tree| {
        let fp = git::tree_fingerprint(root, &tree)?;
        git::export(root, &tree, dir)?;
        clear_output(root, dir)?;
        Ok(fp)
    });
    if r.is_err() {
        let _ = std::fs::remove_dir_all(dir);
    }
    r
}

/// Removes the declared build output from an exported copy of the project in
/// `dir`, so a tracked or symlinked target cannot seed the copy — after
/// refusing it when any component of its path is a symlink there, so nothing
/// behind a link is deleted (CHG-049, SYR-023). One helper for every exported
/// copy, the red-base copy included (SYR-027).
fn clear_output(root: &Path, dir: &Path) -> Result<(), String> {
    let Some(rel) = output_rel(root) else { return Ok(()) };
    refuse_output_link(dir, &rel)?;
    let t = dir.join(&rel);
    match std::fs::symlink_metadata(&t) {
        Ok(m) if m.is_dir() => std::fs::remove_dir_all(&t).map_err(|e| e.to_string()),
        Ok(_) => std::fs::remove_file(&t).map_err(|e| e.to_string()),
        Err(_) => Ok(()),
    }
}

/// Runs `se/gate mutate` with `args` on a clean copy of the current tree.
pub fn run_mutate(root: &Path, args: &[&std::ffi::OsStr]) -> Result<std::process::Output, String> {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!("se-clean-{}-{nanos}", std::process::id()));
    let _guard = Cleanup(vec![dir.clone()]);
    // One mutation run at a time per project, like any gate (CHG-040): a
    // gate that is already running finishes before this copy is made.
    let _lock = GateLock::take(root)?;
    // Refused before the copy is made and the sandbox binds it, so nothing
    // behind a symlinked build output is deleted, created or written
    // (CHG-049, SYR-023).
    check_output(root)?;
    clean_copy(root, &dir)?;
    let out = sandboxed(&dir, args, None)?.output().map_err(|e| format!("cannot run {GATE_SCRIPT}: {e}"))?;
    // What the run left in its build output is handed back to the project's.
    copy_back(root, &dir)?;
    Ok(out)
}

/// Hands what a run on a clean copy left in its build output back to the
/// project's own. A declared build output that is a symlink is refused
/// (CHG-041): it resolves to a path se did not choose, which can lie outside
/// the project, and a resolved path outside the project must not receive
/// files. The symlink itself is left alone, never replaced.
fn copy_back(root: &Path, from: &Path) -> Result<(), String> {
    let to = build_output(root);
    if let Ok(rel) = to.strip_prefix(root) {
        let through_link = match root.canonicalize() {
            Ok(canon) => crate::runner::resolved_within(&canon, &to).as_deref() != Some(rel),
            Err(_) => true,
        };
        if through_link || std::fs::symlink_metadata(&to).is_ok_and(|m| m.is_symlink()) {
            return Err(format!(
                "the declared build output {} is a symlink; a resolved path outside the project must not receive files",
                rel.display()
            ));
        }
        copy_files(&from.join(rel), &to);
    }
    Ok(())
}

fn copy_files(from: &Path, to: &Path) {
    let Ok(rd) = std::fs::read_dir(from) else { return };
    let _ = std::fs::create_dir_all(to);
    for e in rd.flatten() {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if std::fs::symlink_metadata(&dst).is_ok_and(|m| m.is_symlink()) {
            continue;
        }
        match e.file_type() {
            Ok(t) if t.is_dir() => copy_files(&src, &dst),
            Ok(t) if t.is_file() => {
                let _ = std::fs::copy(&src, &dst);
            }
            _ => {}
        }
    }
}

/// The script modes one gate call in `mode` runs (CHG-041, SYR-032): the
/// plain modes are the script's own, but `full` is se's composition of its
/// fast and test modes — two sandboxed calls under one lock and one watch,
/// each judged by se, so the script's own full mode is never run: it can
/// exit 0 whatever its parts do. The last part is the test call, and its
/// results are the ones se stamps.
fn script_modes(mode: &str) -> Vec<&str> {
    if mode == "full" { vec!["fast", "test"] } else { vec![mode] }
}

/// Lines of failed parts' own output a composed gate ends with, shared between
/// the parts; with their headings they fit the shortest tail shown of it.
const PART_LINES: usize = 26;

fn run_in(root: &Path, mode: &str, clean: bool) -> Result<GateRun, String> {
    if !MODES.contains(&mode) {
        return Err(format!("unknown gate mode '{mode}'; use one of {}", MODES.join(", ")));
    }
    let script = root.join(GATE_SCRIPT);
    if !script.is_file() {
        return Err(format!("{GATE_SCRIPT} does not exist; create it with fast, test and full modes (spec 7.6)"));
    }
    // Refused before the run makes or binds anything, clean copy or not, so
    // nothing behind a symlinked build output is deleted, created or written
    // (CHG-049, SYR-023).
    check_output(root)?;
    // One gate at a time per project (CHG-040): a second gate waits here
    // until this one has stamped its results, instead of racing it for them.
    let _lock = GateLock::take(root)?;
    let kept = root.join(RESULTS_DIR).join(mode);
    if kept.exists() {
        std::fs::remove_dir_all(&kept).map_err(|e| format!("cannot clear {}: {e}", kept.display()))?;
    }
    std::fs::create_dir_all(&kept).map_err(|e| e.to_string())?;
    // A fresh directory per script call, outside the project, owned by this
    // call. Only the last one — the test call of a composed full run — holds
    // the results se stamps (SYR-032).
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let parts = script_modes(mode);
    let base = std::env::temp_dir().join(format!("se-results-{}-{nanos}", std::process::id()));
    let mut results: Vec<std::path::PathBuf> = Vec::new();
    for i in 0..parts.len() {
        let dir = base.join(i.to_string());
        std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
        results.push(dir);
    }
    let copy_dir = std::env::temp_dir().join(format!("se-clean-{}-{nanos}", std::process::id()));
    // Removes all of them on every exit, error paths included.
    let mut cleaned = results.clone();
    cleaned.push(base.clone());
    cleaned.push(copy_dir.clone());
    let _guard = Cleanup(cleaned);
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
    // Both parts of a composed full run, like the one call of a plain mode,
    // run under the one lock and the one watch taken above; se judges each
    // part's exit status itself and fails the gate if either is nonzero, so
    // a part that fails cannot be composed away (SYR-032).
    let mut output = String::new();
    let mut code = 0;
    let mut failure = None;
    let mut failed: Vec<(&str, i32, String)> = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        let r = &results[i];
        let arg = std::ffi::OsStr::new(part);
        let out = sandboxed(exec, &[arg], Some(r))
            .and_then(|mut c| c.env("SE_RESULTS", r).output().map_err(|e| format!("cannot run {GATE_SCRIPT}: {e}")));
        match out {
            Ok(o) => {
                let mut own = String::from_utf8_lossy(&o.stdout).into_owned();
                own.push_str(&String::from_utf8_lossy(&o.stderr));
                output.push_str(&own);
                let c = o.status.code().unwrap_or(-1);
                if c != 0 && parts.len() > 1 {
                    failed.push((part, c, own));
                }
                if code == 0 && c != 0 {
                    code = c;
                }
            }
            Err(e) => {
                failure = Some(e);
                break;
            }
        }
    }
    if let Some(d) = &copy {
        let _ = std::fs::remove_dir_all(d);
    }
    let (tampered, kept_se) =
        if judges_session(watched.is_some()) { (watch.check_and_restore(), Vec::new()) } else { watch.check_keep_se() };
    if let Some(e) = failure {
        return Err(e);
    }
    let after = git::fingerprint(root)?;
    let unstamped = if tampered && !kept_se.is_empty() {
        Some(format!(
            "git configuration changed while the gate ran and was restored; se/ changed too, kept as is: {}; results are not evidence",
            kept_se.join(", ")
        ))
    } else if tampered {
        Some("the gate changed se/ or git configuration; restored, and results are not evidence".to_owned())
    } else if !kept_se.is_empty() {
        Some(format!("se/ changed while the gate ran, kept as is: {}; results are not evidence", kept_se.join(", ")))
    } else if before != after {
        Some("the code tree changed while the gate ran; results are not evidence".to_owned())
    } else if cfg!(target_os = "linux") && output.contains("Read-only file system") {
        Some("the gate tried to write outside its build output and was blocked; results are not evidence".to_owned())
    } else {
        None
    };
    // Parse inside this call, from the directory se owns, then discard it.
    // The stamped results are the test call's (SYR-032).
    let plan = Plan::load(root).unwrap_or_else(|_| Plan::parse(""));
    let stamp = unstamped.is_none().then_some(before.as_str());
    let stamped = results.last().expect("a gate call runs at least one script mode");
    let parsed = evidence::ingest(root, &plan, stamped, stamp);
    for p in &parsed.problems {
        output.push_str(&format!("evidence: {p}\n"));
    }
    // Last, so no other output pushes a failed part out of the tail (SYR-035).
    for (part, c, own) in &failed {
        let lines: Vec<&str> = own.lines().collect();
        let last = &lines[lines.len().saturating_sub(PART_LINES / failed.len())..];
        output.push_str(&format!("failed part {part} (exit {c}):\n{}\n", last.join("\n")));
    }
    evidence::store(root, mode, &parsed.records)?;
    if let Ok(rd) = std::fs::read_dir(stamped) {
        for e in rd.flatten().filter(|e| e.path().is_file()) {
            let name = e.file_name();
            if name != evidence::RECORDS_FILE && name != STAMP_FILE {
                let _ = std::fs::copy(e.path(), kept.join(&name));
            }
        }
    }
    let _ = std::fs::remove_dir_all(stamped);
    if unstamped.is_none() {
        std::fs::write(kept.join(STAMP_FILE), format!("{before}\n")).map_err(|e| e.to_string())?;
    }
    runner::note_gate_tamper(root, watched, mode, tampered)?;
    Ok(GateRun { code, fingerprint: unstamped.is_none().then_some(before), output, unstamped })
}
