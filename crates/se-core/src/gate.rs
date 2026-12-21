//! `se gate`: runs the project's `se/gate` script and stamps its results with
//! the code tree fingerprint (spec 7.6). Only results stamped here count.

use crate::evidence::{RESULTS_DIR, STAMP_FILE};
use crate::git;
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

pub fn run(root: &Path, mode: &str) -> Result<GateRun, String> {
    if !MODES.contains(&mode) {
        return Err(format!("unknown gate mode '{mode}'; use one of {}", MODES.join(", ")));
    }
    let script = root.join(GATE_SCRIPT);
    if !script.is_file() {
        return Err(format!("{GATE_SCRIPT} does not exist; create it with fast, test and full modes (spec 7.6)"));
    }
    let results = root.join(RESULTS_DIR).join(mode);
    if results.exists() {
        std::fs::remove_dir_all(&results).map_err(|e| format!("cannot clear {}: {e}", results.display()))?;
    }
    std::fs::create_dir_all(&results).map_err(|e| e.to_string())?;
    let before = git::fingerprint(root)?;
    // While a session runs the gate, watch the whole tree, `se/` included
    // (CHG-030): nothing may change then, and the session that changed
    // anything is failed by `report` as tampering.
    let watched = runner::gate_watch(root);
    let out = Command::new(&script)
        .arg(mode)
        .current_dir(root)
        .env("SE_RESULTS", &results)
        .output()
        .map_err(|e| format!("cannot run {GATE_SCRIPT}: {e}"))?;
    let after = git::fingerprint(root)?;
    let output = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    let code = out.status.code().unwrap_or(-1);
    let unstamped = if before != after {
        Some("the code tree changed while the gate ran; results are not evidence".to_owned())
    } else {
        std::fs::write(results.join(STAMP_FILE), format!("{before}\n")).map_err(|e| e.to_string())?;
        None
    };
    runner::note_gate_tamper(root, watched, mode)?;
    Ok(GateRun { code, fingerprint: unstamped.is_none().then_some(before), output, unstamped })
}
