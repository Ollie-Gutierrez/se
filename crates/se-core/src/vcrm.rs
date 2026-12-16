//! Verification Cross Reference Matrix (spec 3.7, 7.7): every item with
//! `verify:` against fresh evidence. `se` judges; tests only supply data.

use crate::evidence::{Kind, Record, Verdict};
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

#[derive(Debug, Serialize)]
pub struct MethodRow {
    pub method: String,
    pub status: Status,
    pub detail: Vec<String>,
}

#[derive(Debug, Serialize)]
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

pub fn build(
    p: &Project,
    records: &[Record],
    fingerprint: Option<&str>,
    environments: &[String],
) -> Vcrm {
    let mut by_item: HashMap<Id, Vec<&Record>> = HashMap::new();
    let mut orphans = Vec::new();
    for r in records {
        match r.id() {
            Some(id) if p.get(&id).is_some() => by_item.entry(id).or_default().push(r),
            _ => orphans.push(format!(
                "{} ({})",
                r.item,
                r.source.as_deref().unwrap_or("?")
            )),
        }
    }
    orphans.sort();
    orphans.dedup();
    let mut items: Vec<&Item> = p
        .items()
        .filter(|i| !i.is_retired() && i.get("verify").is_some())
        .collect();
    items.sort_by(|a, b| a.id.cmp(&b.id));
    let rows = items
        .into_iter()
        .map(|i| {
            let recs = by_item.get(&i.id).map(Vec::as_slice).unwrap_or_default();
            row(i, recs, fingerprint, environments)
        })
        .collect();
    Vcrm {
        fingerprint: fingerprint.map(str::to_owned),
        rows,
        orphans,
    }
}

fn row(i: &Item, recs: &[&Record], fp: Option<&str>, envs: &[String]) -> Row {
    let check_src = i.get("check").map(str::to_owned);
    let pred = check_src.as_deref().map(Predicate::parse);
    let methods = i
        .list("verify")
        .into_iter()
        .map(|m| {
            let mine: Vec<&Record> = recs.iter().copied().filter(|r| r.method == m).collect();
            let fresh_recs: Vec<&Record> = mine.iter().copied().filter(|r| fresh(r, fp)).collect();
            let mut detail = Vec::new();
            let verdicts: Vec<&Record> = fresh_recs
                .iter()
                .copied()
                .filter(|r| r.kind == Kind::Verdict)
                .collect();
            let failed = verdicts
                .iter()
                .filter(|r| r.result == Some(Verdict::Fail))
                .count();
            let skipped = verdicts
                .iter()
                .filter(|r| r.result == Some(Verdict::Skip))
                .count();
            let passed = verdicts.len() - failed - skipped;
            if !verdicts.is_empty() {
                detail.push(format!(
                    "verdicts: {passed} pass, {failed} fail, {skipped} skip"
                ));
            }
            for r in verdicts.iter().filter(|r| r.result != Some(Verdict::Pass)) {
                detail.push(
                    format!(
                        "  {:?}: {}",
                        r.result.unwrap_or(Verdict::Fail),
                        r.source.as_deref().unwrap_or("?")
                    )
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
                            detail.push(format!(
                                "env '{env}' is not declared in the SEMP ## Environments"
                            ));
                            Status::Invalid
                        }
                        env => {
                            let usable: Vec<&Record> = fresh_recs
                                .iter()
                                .copied()
                                .filter(|r| {
                                    r.kind == Kind::Measurement
                                        && env.is_none_or(|e| r.env.as_deref() == Some(e))
                                })
                                .collect();
                            let outcome = pr.eval(&|metric| {
                                usable
                                    .iter()
                                    .filter(|r| r.metric.as_deref() == Some(metric))
                                    .flat_map(|r| {
                                        r.all_samples()
                                            .into_iter()
                                            .map(|v| (v, r.unit.clone().unwrap_or_default()))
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
                detail.push(format!(
                    "{} record(s) from another code tree; rerun `se gate`",
                    mine.len()
                ));
                Status::Stale
            } else {
                Status::NoEvidence
            };
            MethodRow {
                method: m.to_owned(),
                status,
                detail,
            }
        })
        .collect::<Vec<_>>();
    let status = methods
        .iter()
        .map(|m| m.status)
        .min()
        .unwrap_or(Status::NoEvidence);
    Row {
        id: i.id.raw.clone(),
        title: i.title.clone(),
        status,
        criteria: i.get("criteria").map(str::to_owned),
        check: check_src,
        methods,
    }
}
