//! Baseline comparison: requirement volatility and interface maturity changes.

use crate::check::{Finding, Severity};
use crate::git;
use crate::item::{File, render_item};
use crate::project::Project;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;

/// Prefixes counted as requirements.
const REQUIREMENTS: &[&str] = &["STR", "SYR"];

struct Snap {
    prefix: String,
    text: String,
    maturity: Option<String>,
    file: std::path::PathBuf,
    line: usize,
}

fn snap_files<'a>(files: impl Iterator<Item = &'a File>) -> BTreeMap<String, Snap> {
    files
        .flat_map(|f| f.items())
        .map(|i| {
            let snap = Snap {
                prefix: i.id.prefix.clone(),
                text: render_item(i),
                maturity: i.get("maturity").map(|m| m.trim().to_owned()),
                file: i.file.clone(),
                line: i.line,
            };
            (i.id.raw.clone(), snap)
        })
        .collect()
}

fn snap_at(root: &Path, rev: &str) -> Result<BTreeMap<String, Snap>, String> {
    let files: Vec<File> = git::files_at(root, rev, "se")
        .into_iter()
        .filter(|p| p.extension().is_some_and(|e| e == "md"))
        .filter_map(|p| git::show(root, rev, &p).map(|s| File::parse(p, &s).0))
        .collect();
    if files.is_empty() {
        return Err(format!("no items found at '{rev}'"));
    }
    Ok(snap_files(files.iter()))
}

#[derive(Debug, Serialize)]
pub struct MaturityChange {
    pub id: String,
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub added: usize,
    pub changed: usize,
    pub removed: usize,
    pub maturity: Vec<MaturityChange>,
}

/// Volatility and maturity changes between two baselines (any git revisions).
pub fn report(root: &Path, a: &str, b: &str) -> Result<Report, String> {
    let (x, y) = (snap_at(root, a)?, snap_at(root, b)?);
    let req = |s: &Snap| REQUIREMENTS.contains(&s.prefix.as_str());
    let added = y.iter().filter(|(k, s)| req(s) && !x.contains_key(*k)).count();
    let removed = x.iter().filter(|(k, s)| req(s) && !y.contains_key(*k)).count();
    let changed = y.iter().filter(|(k, s)| req(s) && x.get(*k).is_some_and(|o| o.text != s.text)).count();
    let mut maturity: Vec<MaturityChange> = y
        .iter()
        .filter(|(_, s)| s.prefix == "IF")
        .filter_map(|(k, s)| {
            let before = x.get(k).and_then(|o| o.maturity.clone());
            (before != s.maturity).then(|| MaturityChange { id: k.clone(), from: before, to: s.maturity.clone() })
        })
        .collect();
    maturity.extend(x.iter().filter(|(k, s)| s.prefix == "IF" && !y.contains_key(*k)).map(|(k, s)| MaturityChange {
        id: k.clone(),
        from: s.maturity.clone(),
        to: None,
    }));
    Ok(Report { added, changed, removed, maturity })
}

/// Interfaces whose maturity differs from the latest baseline without a new or
/// changed CHG or DEF citing them.
pub fn check(p: &Project) -> Vec<Finding> {
    let Some(tag) = git::latest_baseline(&p.root) else { return Vec::new() };
    let Ok(base) = snap_at(&p.root, &tag) else { return Vec::new() };
    let now = snap_files(p.files.iter());
    let cited = |id: &str| {
        now.iter().any(|(k, s)| {
            matches!(s.prefix.as_str(), "CHG" | "DEF")
                && base.get(k).is_none_or(|o| o.text != s.text)
                && p.items().any(|i| {
                    i.id.raw == *k
                        && (i.ids("from").iter().any(|f| f.raw == id)
                            || crate::item::Id::find_all(&i.body).iter().any(|f| f.raw == id))
                })
        })
    };
    now.iter()
        .filter(|(_, s)| s.prefix == "IF")
        .filter_map(|(k, s)| {
            let o = base.get(k)?;
            (o.maturity != s.maturity && !cited(k)).then(|| Finding {
                severity: Severity::Error,
                code: "interface-maturity",
                item: Some(k.clone()),
                file: s.file.clone(),
                line: s.line,
                message: format!(
                    "{k} maturity changed from {} to {} after the baseline; add a CHG that cites it",
                    o.maturity.as_deref().unwrap_or("none"),
                    s.maturity.as_deref().unwrap_or("none")
                ),
            })
        })
        .collect()
}
