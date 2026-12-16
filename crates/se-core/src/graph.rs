//! Trace graph queries: `se impact` and `se trace`.

use crate::item::{Id, Item};
use crate::project::{Project, SE_DIR};
use crate::schema::{self, Domain};
use serde::Serialize;
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::path::{Path, PathBuf};

#[derive(Debug, Serialize)]
pub struct CodeRef {
    pub file: PathBuf,
    pub line: usize,
    pub id: String,
    pub text: String,
}

#[derive(Debug, Serialize)]
pub struct Impact {
    /// Items derived from the inputs, transitively, nearest first.
    pub derived: Vec<String>,
    /// Records citing an input or a derived item.
    pub records: Vec<String>,
    /// Lines outside `se/` naming an input or a derived item.
    pub code: Vec<CodeRef>,
}

fn children_map(p: &Project) -> HashMap<Id, Vec<Id>> {
    let mut m: HashMap<Id, Vec<Id>> = HashMap::new();
    for i in p.items() {
        for parent in i.ids("from") {
            m.entry(parent).or_default().push(i.id.clone());
        }
    }
    for v in m.values_mut() {
        v.sort();
        v.dedup();
    }
    m
}

fn is_record(i: &Item) -> bool {
    schema::kind(&i.id.prefix).is_some_and(|k| k.domain == Domain::Record)
}

pub fn impact(p: &Project, ids: &[Id]) -> Impact {
    let kids = children_map(p);
    let index = p.index();
    let mut seen: BTreeSet<Id> = ids.iter().cloned().collect();
    let mut derived = Vec::new();
    let mut queue: VecDeque<Id> = ids.iter().cloned().collect();
    while let Some(n) = queue.pop_front() {
        for c in kids.get(&n).into_iter().flatten() {
            if index.get(c).is_some_and(|i| !is_record(i)) && seen.insert(c.clone()) {
                derived.push(c.raw.clone());
                queue.push_back(c.clone());
            }
        }
    }
    let mut records: Vec<String> = p
        .items()
        .filter(|i| is_record(i) && !seen.contains(&i.id))
        .filter(|i| {
            i.attrs
                .iter()
                .flat_map(|a| Id::find_all(&a.value))
                .any(|r| seen.contains(&r))
        })
        .map(|i| i.id.raw.clone())
        .collect();
    records.sort();
    records.dedup();

    let patterns: Vec<(String, regex::Regex)> = seen
        .iter()
        .map(|id| (id.raw.clone(), id.code_pattern()))
        .collect();
    let mut code = Vec::new();
    for rel in source_files(&p.root) {
        let Ok(text) = std::fs::read_to_string(p.root.join(&rel)) else {
            continue;
        };
        for (n, line) in text.lines().enumerate() {
            for (id, re) in &patterns {
                if re.is_match(line) {
                    code.push(CodeRef {
                        file: rel.clone(),
                        line: n + 1,
                        id: id.clone(),
                        text: line.trim().chars().take(160).collect(),
                    });
                }
            }
        }
    }
    Impact {
        derived,
        records,
        code,
    }
}

/// Project files outside `se/`, respecting git ignores when in a git repo.
fn source_files(root: &Path) -> Vec<PathBuf> {
    let files = crate::git::ls_files(root).unwrap_or_else(|| walk(root));
    files
        .into_iter()
        .filter(|f| !f.starts_with(SE_DIR))
        .collect()
}

fn walk(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || name == "target" || name == "node_modules" {
                continue;
            }
            if p.is_dir() {
                stack.push(p);
            } else if let Ok(rel) = p.strip_prefix(root) {
                out.push(rel.to_path_buf());
            }
        }
    }
    out.sort();
    out
}

#[derive(Debug, Serialize)]
pub struct TraceRow {
    pub id: String,
    pub title: String,
    pub node: String,
    pub parents: Vec<String>,
    pub children: Vec<String>,
    pub retired: bool,
}

/// The RTM: every non-record item with its parents and children, in layer order.
pub fn trace(p: &Project, node: Option<&str>) -> Vec<TraceRow> {
    let kids = children_map(p);
    let index = p.index();
    let order = |i: &Item| {
        schema::KINDS
            .iter()
            .position(|k| k.prefix == i.id.prefix)
            .unwrap_or(usize::MAX)
    };
    let mut items: Vec<&Item> = p
        .items()
        .filter(|i| !is_record(i))
        .filter(|i| node.is_none_or(|n| Project::node_of(&i.file) == n))
        .collect();
    items.sort_by(|a, b| (order(a), &a.id).cmp(&(order(b), &b.id)));
    items
        .into_iter()
        .map(|i| TraceRow {
            id: i.id.raw.clone(),
            title: i.title.clone(),
            node: Project::node_of(&i.file),
            parents: i.ids("from").iter().map(|x| x.raw.clone()).collect(),
            children: kids
                .get(&i.id)
                .into_iter()
                .flatten()
                .filter(|c| index.get(c).is_some_and(|ci| !is_record(ci)))
                .map(|x| x.raw.clone())
                .collect(),
            retired: i.is_retired(),
        })
        .collect()
}
