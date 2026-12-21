//! Verification Cross Reference Matrix (spec 3.7, 7.7): every item with
//! `verify:` against fresh evidence. `se` judges; tests only supply data.

use crate::evidence::{Kind, Record, Verdict};
use crate::git;
use crate::item::{Id, Item};
use crate::predicate::Predicate;
use crate::project::Project;
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    Failed,
    Invalid,
    Stale,
    NoEvidence,
    Satisfied,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::Failed => "failed",
            Status::Invalid => "invalid",
            Status::Stale => "stale",
            Status::NoEvidence => "no-evidence",
            Status::Satisfied => "satisfied",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct MethodRow {
    pub method: String,
    pub status: Status,
    pub detail: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Row {
    pub id: String,
    pub title: String,
    pub status: Status,
    pub criteria: Option<String>,
    pub check: Option<String>,
    pub methods: Vec<MethodRow>,
}

#[derive(Debug, Serialize)]
pub struct Vcrm {
    pub fingerprint: Option<String>,
    pub rows: Vec<Row>,
    /// Records naming items that do not exist.
    pub orphans: Vec<String>,
}

/// Evidence counts only for the code tree it was produced or signed on.
fn fresh(r: &Record, fp: Option<&str>) -> bool {
    r.fingerprint.is_some() && r.fingerprint.as_deref() == fp
}

/// Fingerprints of the files items name with `inspects:`; None where git
/// cannot read them. A signed record for such an item is judged against its
/// scope, and every other record, gate results included, against all code.
fn scopes(p: &Project) -> HashMap<String, Option<String>> {
    p.items()
        .filter(|i| i.get("inspects").is_some_and(|v| !v.trim().is_empty()))
        .map(|i| (i.id.raw.clone(), git::scoped_fingerprint(&p.root, &i.list("inspects")).ok()))
        .collect()
}

/// The code evidence is judged against: all of it, or the `inspects:` scope
/// of the item a record was signed for.
struct Trees<'a> {
    all: Option<&'a str>,
    scopes: &'a HashMap<String, Option<String>>,
}

impl<'a> Trees<'a> {
    /// The fingerprint `r` counts against: the `inspects:` scope of `id` when
    /// the record is signed and the item names one, all code otherwise, so
    /// gate results are never scoped.
    fn of(&self, r: &Record, id: &str) -> Option<&'a str> {
        match (r.signed.is_some(), self.scopes.get(id).and_then(|s| s.as_deref())) {
            (true, Some(s)) => Some(s),
            _ => self.all,
        }
    }
}

pub fn build(p: &Project, records: &[Record], fingerprint: Option<&str>, environments: &[String]) -> Vcrm {
    let scoped = scopes(p);
    let trees = Trees { all: fingerprint, scopes: &scoped };
    let mut by_item: HashMap<Id, Vec<&Record>> = HashMap::new();
    let mut orphans = Vec::new();
    for r in records {
        match r.id() {
            Some(id) if p.get(&id).is_some() => by_item.entry(id).or_default().push(r),
            _ => orphans.push(format!("{} ({})", r.item, r.source.as_deref().unwrap_or("?"))),
        }
    }
    orphans.sort();
    orphans.dedup();
    // Matrix membership: leaf requirements carry verification; their ancestors
    // are verified through them, so they appear with a rolled-up status.
    let kids = children_map(p);
    let _leaf: Vec<&Item> = Vec::new();
    let in_matrix = |i: &Item| {
        let mut seen = vec![i.id.clone()];
        let mut frontier = vec![i.id.clone()];
        while let Some(n) = frontier.pop() {
            for c in kids.get(&n).into_iter().flatten() {
                if p.get(c).is_some_and(|ci| !ci.is_retired() && ci.get("verify").is_some()) {
                    return true;
                }
                if seen.contains(c) {
                    continue;
                }
                seen.push(c.clone());
                frontier.push(c.clone());
            }
        }
        false
    };
    let mut items: Vec<&Item> =
        p.items().filter(|i| !i.is_retired() && (i.get("verify").is_some() || in_matrix(i))).collect();
    items.sort_by(|a, b| a.id.cmp(&b.id));
    items.sort_by(|a, b| a.id.cmp(&b.id));
    let mut memo = HashMap::new();
    let rows = items.into_iter().map(|i| row(i, &by_item, &trees, environments, &kids, p, &mut memo)).collect();
    Vcrm { fingerprint: fingerprint.map(str::to_owned), rows, orphans }
}

/// Worst status wins, so a parent is satisfied only when every derived
/// requirement is satisfied, and any failure or staleness surfaces.
fn worst(a: Status, b: Status) -> Status {
    if a <= b { a } else { b }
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

fn row(
    i: &Item,
    by_item: &HashMap<Id, Vec<&Record>>,
    trees: &Trees,
    envs: &[String],
    kids: &HashMap<Id, Vec<Id>>,
    p: &Project,
    memo: &mut HashMap<Id, Row>,
) -> Row {
    if let Some(r) = memo.get(&i.id) {
        return clone_row(r);
    }
    let out = if i.get("verify").is_some() {
        let recs = by_item.get(&i.id).map(Vec::as_slice).unwrap_or_default();
        row_leaf(i, recs, trees, envs)
    } else {
        // Verified through children (DEC-002): verification lives on the leaf
        // requirements and closes upward through the trace chain.
        let mut status = Status::Satisfied;
        let mut detail = Vec::new();
        let mut children: Vec<&Item> = kids
            .get(&i.id)
            .into_iter()
            .flatten()
            .filter_map(|c| p.get(c))
            .filter(|c| !c.is_retired() && (c.get("verify").is_some() || has_verifying_descendant(c, kids, p)))
            .collect();
        children.sort_by(|a, b| a.id.cmp(&b.id));
        for c in &children {
            let cr = row(c, by_item, trees, envs, kids, p, memo);
            status = worst(status, cr.status);
            detail.push(format!("{} {}", c.id, cr.status.label()));
        }
        if children.is_empty() {
            detail.push("no derived requirements carry verification yet".into());
            status = Status::NoEvidence;
        }
        Row {
            id: i.id.raw.clone(),
            title: i.title.clone(),
            status,
            criteria: i.get("criteria").map(str::to_owned),
            check: None,
            methods: vec![MethodRow { method: "through children".into(), status, detail }],
        }
    };
    memo.insert(i.id.clone(), out.clone());
    out
}

fn clone_row(r: &Row) -> Row {
    Row {
        id: r.id.clone(),
        title: r.title.clone(),
        status: r.status,
        criteria: r.criteria.clone(),
        check: r.check.clone(),
        methods: r.methods.clone(),
    }
}

/// Whether any descendant of `i` carries verification.
fn has_verifying_descendant(i: &Item, kids: &HashMap<Id, Vec<Id>>, p: &Project) -> bool {
    let mut seen = vec![i.id.clone()];
    let mut frontier = vec![i.id.clone()];
    while let Some(n) = frontier.pop() {
        for c in kids.get(&n).into_iter().flatten() {
            match p.get(c) {
                Some(ci) if !ci.is_retired() && ci.get("verify").is_some() => return true,
                Some(ci) if !ci.is_retired() && !seen.contains(c) => {
                    seen.push(c.clone());
                    frontier.push(c.clone());
                }
                _ => {}
            }
        }
    }
    false
}

fn row_leaf(i: &Item, recs: &[&Record], trees: &Trees, envs: &[String]) -> Row {
    let check_src = i.get("check").map(str::to_owned);
    let pred = check_src.as_deref().map(Predicate::parse);
    let methods = i
        .list("verify")
        .into_iter()
        .map(|m| {
            let mine: Vec<&Record> = recs.iter().copied().filter(|r| r.method == m).collect();
            let fresh_recs: Vec<&Record> = mine.iter().copied().filter(|r| fresh(r, trees.of(r, &i.id.raw))).collect();
            let mut detail = Vec::new();
            let verdicts: Vec<&Record> = fresh_recs.iter().copied().filter(|r| r.kind == Kind::Verdict).collect();
            let failed = verdicts.iter().filter(|r| r.result == Some(Verdict::Fail)).count();
            let skipped = verdicts.iter().filter(|r| r.result == Some(Verdict::Skip)).count();
            let passed = verdicts.len() - failed - skipped;
            if !verdicts.is_empty() {
                detail.push(format!("verdicts: {passed} pass, {failed} fail, {skipped} skip"));
            }
            for r in verdicts.iter().filter(|r| r.result != Some(Verdict::Pass)) {
                detail.push(
                    format!("  {:?}: {}", r.result.unwrap_or(Verdict::Fail), r.source.as_deref().unwrap_or("?"))
                        .to_lowercase(),
                );
            }
            let measured = matches!(m, "T" | "A") && pred.is_some();
            let status = if measured {
                match pred.as_ref().unwrap() {
                    Err(e) => {
                        detail.push(format!("check does not parse: {e}"));
                        Status::Invalid
                    }
                    Ok(pr) => match pr.env() {
                        Some(env) if !envs.iter().any(|e| e == env) => {
                            detail.push(format!("env '{env}' is not declared in the SEMP ## Environments"));
                            Status::Invalid
                        }
                        env => {
                            let usable: Vec<&Record> = fresh_recs
                                .iter()
                                .copied()
                                .filter(|r| {
                                    r.kind == Kind::Measurement && env.is_none_or(|e| r.env.as_deref() == Some(e))
                                })
                                .collect();
                            let outcome = pr.eval(&|metric| {
                                usable
                                    .iter()
                                    .filter(|r| r.metric.as_deref() == Some(metric))
                                    .flat_map(|r| {
                                        r.all_samples().into_iter().map(|v| (v, r.unit.clone().unwrap_or_default()))
                                    })
                                    .collect()
                            });
                            detail.extend(outcome.lines);
                            if failed > 0 {
                                Status::Failed
                            } else if usable.is_empty() {
                                if mine.iter().any(|r| r.kind == Kind::Measurement) {
                                    Status::Stale
                                } else {
                                    Status::NoEvidence
                                }
                            } else if outcome.pass {
                                Status::Satisfied
                            } else {
                                Status::Failed
                            }
                        }
                    },
                }
            } else if failed > 0 {
                Status::Failed
            } else if passed > 0 && skipped == 0 {
                Status::Satisfied
            } else if fresh_recs.is_empty() && !mine.is_empty() {
                detail.push(format!("{} record(s) from another code tree; rerun `se gate`", mine.len()));
                Status::Stale
            } else {
                Status::NoEvidence
            };
            MethodRow { method: m.to_owned(), status, detail }
        })
        .collect::<Vec<_>>();
    let status = methods.iter().map(|m| m.status).min().unwrap_or(Status::NoEvidence);
    Row {
        id: i.id.raw.clone(),
        title: i.title.clone(),
        status,
        criteria: i.get("criteria").map(str::to_owned),
        check: check_src,
        methods,
    }
}
