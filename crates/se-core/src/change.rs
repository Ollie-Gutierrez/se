//! Change control on baselined items: items that differ from the latest
//! baseline tag (`se/*`) need a new or changed CHG or DEF citing them.

use crate::check::{Finding, Severity};
use crate::git;
use crate::item::{File, Id, Item, render_item};
use crate::project::Project;
use crate::schema::{self, Domain};
use std::collections::HashMap;
use std::path::Path;

/// Rendered text of each item in the baseline version of `file`.
fn baseline_items(root: &Path, tag: &str, file: &Path) -> Option<HashMap<Id, String>> {
    let src = git::show(root, tag, file)?;
    let (f, _) = File::parse(file.to_path_buf(), &src);
    Some(f.items().map(|i| (i.id.clone(), render_item(i))).collect())
}

fn is_record(i: &Item) -> bool {
    schema::kind(&i.id.prefix).is_none_or(|k| k.domain == Domain::Record)
}

/// Baselined items whose content differs from the baseline, with whether a
/// new or changed record cites them.
fn changed(p: &Project) -> Vec<(&Item, bool)> {
    let Some(tag) = git::latest_baseline(&p.root) else { return Vec::new() };
    let mut base: HashMap<&Path, Option<HashMap<Id, String>>> = HashMap::new();
    for f in &p.files {
        base.insert(&f.path, baseline_items(&p.root, &tag, &f.path));
    }
    let was = |i: &Item| base.get(i.file.as_path()).and_then(|m| m.as_ref()).and_then(|m| m.get(&i.id));
    let records: Vec<&Item> =
        p.items().filter(|i| is_record(i) && was(i).is_none_or(|t| *t != render_item(i))).collect();
    p.items()
        .filter(|i| !is_record(i))
        .filter(|i| was(i).is_some_and(|t| *t != render_item(i)))
        .map(|i| {
            let cited = records.iter().any(|r| {
                matches!(r.id.prefix.as_str(), "CHG" | "DEF")
                    && (r.ids("from").contains(&i.id) || Id::find_all(&r.body).contains(&i.id))
            });
            (i, cited)
        })
        .collect()
}

/// Whether `body` names `path` as a whole token, not as part of a longer name.
fn names_path(body: &str, path: &str) -> bool {
    body.split(|c: char| c.is_whitespace() || "`,;:()'\"".contains(c)).any(|t| t.trim_end_matches('.') == path)
}

/// Whether a CHG approved by the owner cites the file `path`, as the `se/` records stood at
/// `rev`. Reading the records from a snapshot taken before a session keeps an agent from
/// approving its own change.
pub fn approves_path_at(root: &Path, rev: &str, path: &str) -> bool {
    git::files_at(root, rev, "se")
        .into_iter()
        .filter(|f| f.extension().is_some_and(|e| e == "md"))
        .filter_map(|f| git::show(root, rev, &f).map(|src| File::parse(f, &src).0))
        .flat_map(|f| f.items().cloned().collect::<Vec<_>>())
        .any(|i| {
            i.id.prefix == "CHG"
                && i.get("approved").is_some_and(|a| a.trim().starts_with("yes"))
                && names_path(&i.body, path)
        })
}

pub fn check(p: &Project) -> Vec<Finding> {
    changed(p)
        .into_iter()
        .filter(|(_, cited)| !cited)
        .map(|(i, _)| Finding {
            severity: Severity::Error,
            code: "baselined-change",
            item: Some(i.id.raw.clone()),
            file: i.file.clone(),
            line: i.line,
            message: format!("{} changed after the baseline; add a CHG or DEF that cites it", i.id),
        })
        .collect()
}

/// Sets to todo every task that delivers a changed baselined item.
pub fn reopen(p: &Project) -> std::io::Result<Vec<Id>> {
    let ids: Vec<Id> = changed(p).into_iter().map(|(i, _)| i.id.clone()).collect();
    let mut reopened = Vec::new();
    if ids.is_empty() {
        return Ok(reopened);
    }
    for f in &p.files {
        let mut file = f.clone();
        let mut dirty = false;
        for t in file.items_mut().filter(|t| t.id.prefix == "TSK") {
            if t.ids("see").iter().any(|s| ids.contains(s)) && t.get("status").is_some_and(|s| s.trim() != "todo") {
                t.set("status", "todo");
                reopened.push(t.id.clone());
                dirty = true;
            }
        }
        if dirty {
            std::fs::write(p.root.join(&f.path), file.render())?;
        }
    }
    Ok(reopened)
}
