//! Review records at Project Plan gates (STR-027, STR-028) and the verdicts
//! the review ledger holds for changes made outside se (STR-040).

use crate::plan::Plan;
use crate::runner::LEDGER_FILE;
use serde_json::Value;
use std::path::Path;

pub const REVIEW_DIR: &str = "se/reviews";

/// Checks one planned gate: a review record must exist, and a sign-off by the owner where the plan asks.
pub fn check(root: &Path, gate: &str) -> Result<(), String> {
    let plan = Plan::load(root).map_err(|e| e.to_string())?;
    let rows = plan.table("Gates").unwrap_or_default();
    let row = rows
        .iter()
        .find(|r| r.first().is_some_and(|g| g.eq_ignore_ascii_case(gate)))
        .ok_or_else(|| format!("gate {gate} is not named in the Project Plan"))?;
    let owner = row.get(1).is_some_and(|c| c.eq_ignore_ascii_case("yes"));
    let prefix = format!("{}-", gate.to_lowercase());
    let newest = std::fs::read_dir(root.join(REVIEW_DIR))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_lowercase();
            let n = name.strip_prefix(&prefix)?.strip_suffix(".md")?.parse::<u64>().ok()?;
            Some((n, e.path()))
        })
        .max_by_key(|(n, _)| *n);
    let Some((n, path)) = newest else {
        return Err(format!("gate {gate} has no review record {REVIEW_DIR}/{prefix}<n>.md"));
    };
    let rec = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let want = format!("{gate} {n} signed by STK-001").to_lowercase();
    if owner && !rec.lines().any(|l| signs(l, &want)) {
        return Err(format!(
            "gate {gate} requires owner sign-off; record {n} has no '{gate} {n} signed by STK-001' line"
        ));
    }
    Ok(())
}

/// The line starts with the sign-off text and ends there or continues after a non-word character.
fn signs(line: &str, want: &str) -> bool {
    let line = line.trim().to_lowercase();
    line.strip_prefix(want).is_some_and(|rest| rest.chars().next().is_none_or(|c| !c.is_alphanumeric() && c != '-'))
}

/// The latest verdict the review ledger holds for the external change
/// `commit`, or `None` when no entry covers it. An entry covers the change
/// under the key `EXT:<commit>`, with the commit in full or in the short
/// forms git and se print, and the latest verdict for it decides: a fail can
/// be cleared only by a later pass or pass-with-actions.
pub fn external_verdict(root: &Path, commit: &str) -> Option<String> {
    std::fs::read_to_string(root.join(LEDGER_FILE))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter_map(|v| {
            let id = v["key"].as_str()?.strip_prefix("EXT:")?;
            let verdict = v["verdict"].as_str()?;
            (id.len() >= 7 && commit.starts_with(id)).then(|| verdict.to_owned())
        })
        .next_back()
}
