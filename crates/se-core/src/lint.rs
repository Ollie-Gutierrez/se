//! Requirement writing rules (spec 4.2), starter set. Rule numbers follow the
//! INCOSE Guide to Writing Requirements. Every message states the fix.
//!
//! The statement is the first paragraph of an item's body; `criteria:` is
//! linted for the same vagueness rules, since weak criteria make tests weak.

use crate::check::{Finding, Severity};
use crate::item::Item;
use crate::predicate::UNITS;
use crate::semp::Semp;
use regex::Regex;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::LazyLock;

const WORDS: &str = include_str!("../../../knowledge/lint/words.toml");

#[derive(Deserialize)]
struct List {
    name: String,
    fix: String,
    words: Vec<String>,
    #[serde(default)]
    warn: Vec<String>,
    #[serde(default)]
    demonstratives: Vec<String>,
}

struct Phrase {
    text: String,
    re: Regex,
}

struct Rule {
    name: String,
    fix: String,
    error: Vec<Phrase>,
    warn: Vec<Phrase>,
    demonstratives: Vec<Phrase>,
}

fn phrase(p: &str) -> Phrase {
    let body = p
        .split_whitespace()
        .map(regex::escape)
        .collect::<Vec<_>>()
        .join(r"\s+");
    Phrase {
        text: p.to_owned(),
        re: Regex::new(&format!(r"(?i)(?:^|[^\w-]){body}(?:[^\w-]|$)")).unwrap(),
    }
}

static RULES: LazyLock<BTreeMap<String, Rule>> = LazyLock::new(|| {
    let lists: BTreeMap<String, List> =
        toml::from_str(WORDS).expect("knowledge/lint/words.toml parses");
    lists
        .into_iter()
        .map(|(k, l)| {
            let demonstratives = l
                .demonstratives
                .iter()
                .map(|d| Phrase {
                    text: d.clone(),
                    re: Regex::new(&format!(
                        r"(?i)(?:^|[^\w-]){d}\s*(?:[,.;:]|$|\s(?:shall|is|are|was|were|will|must|should|can|has|have)\b)"
                    ))
                    .unwrap(),
                })
                .collect();
            let rule = Rule {
                name: l.name,
                fix: l.fix,
                error: l.words.iter().map(|w| phrase(w)).collect(),
                warn: l.warn.iter().map(|w| phrase(w)).collect(),
                demonstratives,
            };
            (k, rule)
        })
        .collect()
});

static SHALL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\bshall\b").unwrap());
static NUMBER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:^|[\s(<>=≤≥~])(-?\d+(?:\.\d+)?)(?:\s+(\S+))?").unwrap());
static GLUED: LazyLock<Regex> = LazyLock::new(|| {
    let mut units: Vec<&str> = UNITS
        .iter()
        .map(|u| u.0)
        .filter(|u| *u != "%" && *u != "count")
        .collect();
    units.sort_by_key(|u| std::cmp::Reverse(u.len()));
    let alt = units
        .iter()
        .map(|u| regex::escape(u))
        .collect::<Vec<_>>()
        .join("|");
    Regex::new(&format!(r"(?:^|[^\w.])(\d+(?:\.\d+)?)({alt})(?:[^\w/]|$)")).unwrap()
});

/// Requirement layers get the full rule set.
const REQUIREMENT: &[&str] = &["STR", "SYR", "DR", "SSR"];

/// Solution terms from the SEMP: words that mean a design choice, and the layers allowed to use them.
#[derive(Debug, Clone, Default)]
pub struct SolutionTerms {
    pub design_layers: Vec<String>,
    terms: Vec<(String, Regex)>,
}

impl SolutionTerms {
    pub fn new(design_layers: Vec<String>, terms: Vec<String>) -> SolutionTerms {
        let terms = terms.into_iter().map(|t| {
            let re = phrase(&t).re;
            (t, re)
        });
        SolutionTerms {
            design_layers,
            terms: terms.collect(),
        }
    }

    /// Parses `## Solution terms`: a `from: EL, IF, DR` line, then terms separated by commas or list bullets.
    pub fn from_semp(semp: &Semp) -> SolutionTerms {
        let Some(body) = semp.section("Solution terms") else {
            return SolutionTerms::default();
        };
        let mut layers: Vec<String> = vec!["EL".into(), "IF".into(), "DR".into()];
        let mut terms = Vec::new();
        for line in body.lines().map(str::trim).filter(|l| !l.is_empty()) {
            if let Some(f) = line.strip_prefix("from:") {
                layers = crate::item::split_list(f)
                    .into_iter()
                    .map(str::to_owned)
                    .collect();
            } else {
                let line = line.trim_start_matches(['-', '*']).trim();
                terms.extend(
                    crate::item::split_list(line)
                        .into_iter()
                        .map(|t| t.trim_matches('`').to_owned()),
                );
            }
        }
        SolutionTerms::new(layers, terms)
    }
}

struct Out<'a> {
    item: &'a Item,
    suppressed: Vec<String>,
    findings: Vec<Finding>,
}

impl Out<'_> {
    fn add(&mut self, sev: Severity, code: &'static str, line: usize, msg: String) {
        if self.suppressed.iter().any(|s| s == code) {
            return;
        }
        self.findings.push(Finding {
            severity: sev,
            code,
            item: Some(self.item.id.raw.clone()),
            file: self.item.file.clone(),
            line,
            message: msg,
        });
    }
}

fn code(rule: &str) -> &'static str {
    [
        "R6", "R7", "R8", "R9", "R10", "R18", "R24", "R26", "R31", "R34", "R35", "R40",
    ]
    .into_iter()
    .find(|c| *c == rule)
    .expect("known rule")
}

/// First paragraph of the body: the statement.
pub fn statement(i: &Item) -> &str {
    i.body.split("\n\n").next().unwrap_or("").trim()
}

fn words(out: &mut Out, rule: &str, text: &str, field: &str, line: usize) {
    let r = &RULES[rule];
    let c = code(rule);
    for p in &r.error {
        if p.re.is_match(text) {
            out.add(
                Severity::Error,
                c,
                line,
                format!(
                    "{} '{}' in {} {field}: {}",
                    r.name, p.text, out.item.id, r.fix
                ),
            );
        }
    }
    for p in &r.demonstratives {
        if p.re.is_match(text) {
            out.add(
                Severity::Error,
                c,
                line,
                format!(
                    "{} '{}' in {} {field}: {}",
                    r.name, p.text, out.item.id, r.fix
                ),
            );
        }
    }
    for p in &r.warn {
        if p.re.is_match(text) {
            out.add(
                Severity::Warning,
                c,
                line,
                format!(
                    "{} '{}' in {} {field}: {}",
                    r.name, p.text, out.item.id, r.fix
                ),
            );
        }
    }
}

fn has_value_with_unit(text: &str) -> bool {
    NUMBER.captures_iter(text).any(|c| {
        c.get(2).is_some_and(|u| {
            UNITS
                .iter()
                .any(|x| x.0 == u.as_str().trim_end_matches([',', '.', ';', ')']))
        })
    })
}

pub fn lint_item(i: &Item, solution: &SolutionTerms) -> Vec<Finding> {
    if i.is_retired() {
        return vec![];
    }
    let mut out = Out {
        item: i,
        suppressed: vec![],
        findings: vec![],
    };
    if let Some(a) = i.attr("lint-ok") {
        for entry in a.value.split(';').map(str::trim).filter(|e| !e.is_empty()) {
            let (rule, reason) = entry.split_once(char::is_whitespace).unwrap_or((entry, ""));
            if reason.trim().is_empty() {
                out.findings.push(Finding {
                    severity: Severity::Error,
                    code: "lint-ok",
                    item: Some(i.id.raw.clone()),
                    file: i.file.clone(),
                    line: a.line,
                    message: format!("{}: `lint-ok: {rule}` needs a reason, e.g. `lint-ok: {rule} <why the rule does not apply>`", i.id),
                });
            } else {
                out.suppressed.push(rule.to_owned());
            }
        }
    }
    let prefix = i.id.prefix.as_str();
    let is_req = REQUIREMENT.contains(&prefix);
    let is_need = prefix == "NEED";
    let st = statement(i);
    let st_line = i.line + i.attrs.len() + 2;
    let crit = i.attr("criteria");

    if is_req || is_need {
        for rule in ["R7", "R8", "R9", "R35", "R24"] {
            words(&mut out, rule, st, "statement", st_line);
        }
        let r26 = &RULES["R26"];
        for p in &r26.error {
            if p.re.is_match(st) {
                out.add(
                    Severity::Warning,
                    "R26",
                    st_line,
                    format!(
                        "{} '{}' in {} statement: {}",
                        r26.name, p.text, i.id, r26.fix
                    ),
                );
            }
        }
        if let Some(c) = crit {
            for rule in ["R7", "R8", "R9", "R35"] {
                words(&mut out, rule, &c.value, "criteria", c.line);
            }
        }
        for c in GLUED
            .captures_iter(st)
            .chain(crit.into_iter().flat_map(|c| GLUED.captures_iter(&c.value)))
        {
            out.add(
                Severity::Error,
                "R40",
                st_line,
                format!(
                    "'{}{}' in {}: put a space between the number and the unit: \"{} {}\"",
                    &c[1], &c[2], i.id, &c[1], &c[2]
                ),
            );
        }
    }

    if is_req {
        words(&mut out, "R10", st, "statement", st_line);
        let n = SHALL.find_iter(st).count();
        if n != 1 {
            let msg = if n == 0 {
                format!(
                    "no \"shall\" in {} statement: state exactly one obligation as \"<subject> shall <verb> ...\"",
                    i.id
                )
            } else {
                format!(
                    "{n} \"shall\"s in {} statement: one requirement states one obligation; split it into {n} items",
                    i.id
                )
            };
            out.add(Severity::Error, "R18", st_line, msg);
        }
        if i.get("class").is_some_and(|c| c.trim() == "performance") {
            let crit_text = crit.map_or("", |c| c.value.as_str());
            if !has_value_with_unit(st) && !has_value_with_unit(crit_text) {
                out.add(
                    Severity::Error,
                    "R34",
                    st_line,
                    format!("{} is a performance requirement with no value and unit in its statement or criteria: state the threshold, e.g. \"within 2 s\"", i.id),
                );
            }
            for c in NUMBER.captures_iter(st) {
                let unit = c
                    .get(2)
                    .map_or("", |u| u.as_str().trim_end_matches([',', '.', ';', ')']));
                if !UNITS.iter().any(|x| x.0 == unit) {
                    out.add(Severity::Warning, "R6", st_line, format!("'{}' in {} has no unit from the units table: add one (ms, s, MB, Hz, %, count, ...)", &c[1], i.id));
                }
            }
        }
    }

    let design = solution.design_layers.iter().any(|l| l == prefix);
    let record =
        crate::schema::kind(prefix).is_some_and(|k| k.domain == crate::schema::Domain::Record);
    if !design && !record && i.get("constraint").is_none() {
        let text = format!("{}\n{}", i.title, i.body);
        for (t, re) in &solution.terms {
            if re.is_match(&text) {
                out.add(
                    Severity::Error,
                    "R31",
                    i.line,
                    format!(
                        "solution term '{t}' in {} ({}): state what is needed, not how; if the stakeholder imposes it, add `constraint: <why>`",
                        i.id, prefix
                    ),
                );
            }
        }
    }
    out.findings
}

pub fn lint<'a>(items: impl Iterator<Item = &'a Item>, solution: &SolutionTerms) -> Vec<Finding> {
    let mut fs: Vec<Finding> = items.flat_map(|i| lint_item(i, solution)).collect();
    fs.sort_by(|a, b| (a.severity, &a.file, a.line).cmp(&(b.severity, &b.file, b.line)));
    fs
}
