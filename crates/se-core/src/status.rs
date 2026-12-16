//! `se status`: a compact summary for the PEM and for the owner.

use crate::check::{self, Severity};
use crate::cost::{self, Totals};
use crate::project::Project;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Serialize)]
pub struct Status {
    /// Live (non-retired) items per node, per prefix.
    pub nodes: BTreeMap<String, BTreeMap<String, usize>>,
    pub retired: usize,
    pub tbd: usize,
    pub tbr: usize,
    pub tasks: BTreeMap<String, usize>,
    pub errors: usize,
    pub gaps: usize,
    pub warnings: usize,
    pub cost: BTreeMap<String, Totals>,
    /// Malformed cost log lines.
    pub cost_bad_lines: Vec<usize>,
}

pub fn status(p: &Project) -> std::io::Result<Status> {
    let mut nodes: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    let (mut retired, mut tbd, mut tbr) = (0, 0, 0);
    let mut tasks = BTreeMap::new();
    for i in p.items() {
        if i.is_retired() {
            retired += 1;
            continue;
        }
        *nodes
            .entry(Project::node_of(&i.file))
            .or_default()
            .entry(i.id.prefix.clone())
            .or_default() += 1;
        for a in &i.attrs {
            tbd += a.value.matches("TBD").count();
            tbr += a.value.matches("TBR").count();
        }
        tbd += i.body.matches("TBD").count();
        tbr += i.body.matches("TBR").count();
        if i.id.prefix == "TSK" {
            *tasks
                .entry(i.get("status").unwrap_or("todo").to_owned())
                .or_default() += 1;
        }
    }
    let findings = check::check(p, true);
    let count = |s| findings.iter().filter(|f| f.severity == s).count();
    let (entries, cost_bad_lines) = cost::read(&p.root)?;
    Ok(Status {
        nodes,
        retired,
        tbd,
        tbr,
        tasks,
        errors: count(Severity::Error),
        gaps: count(Severity::Gap),
        warnings: count(Severity::Warning),
        cost: cost::by_role(&entries),
        cost_bad_lines,
    })
}
