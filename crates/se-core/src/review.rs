//! Review records at Project Plan gates (STR-027, STR-028).

use crate::plan::Plan;
use std::path::Path;

pub const REVIEW_DIR: &str = "se/reviews";

/// Checks one planned gate: a review record must exist, and a sign-off by the owner where the plan asks.
pub fn check(root: &Path, gate: &str) -> Result<(), String> {
    let plan = Plan::load(root).map_err(|e| e.to_string())?;
    let rows = plan.table("Gates").unwrap_or_default();
    let row = rows
        .iter()
        .find(|r| r.first().is_some_and(|g| g == gate))
        .ok_or_else(|| format!("gate {gate} is not named in the Project Plan"))?;
    let owner = row.get(1).is_some_and(|c| c.eq_ignore_ascii_case("yes"));
    let rec = std::fs::read_to_string(root.join(REVIEW_DIR).join(format!("{gate}.md")))
        .map_err(|_| format!("gate {gate} has no review record in {REVIEW_DIR}/{gate}.md"))?;
    if owner && !rec.lines().any(|l| l.trim().eq_ignore_ascii_case("sign-off: owner")) {
        return Err(format!("gate {gate} requires owner sign-off; none recorded"));
    }
    Ok(())
}
