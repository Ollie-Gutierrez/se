//! Structural checks (spec Appendix C "Always", as far as M1 reaches).

use crate::git;
use crate::item::{Id, Item, first_word};
use crate::plan::{self, PLAN_FILE};
use crate::project::Project;
use crate::schema::{self, Domain};
use regex::Regex;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Gap,
    Warning,
}

#[derive(Debug, Clone, Serialize)]
pub struct Finding {
    pub severity: Severity,
    pub code: &'static str,
    pub item: Option<String>,
    pub file: PathBuf,
    pub line: usize,
    pub message: String,
}

static SHALL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\bshall\b").unwrap());

fn hint(key: &str) -> &'static str {
    match key {
        "from" => "name the parent item IDs it derives from",
        "derivation" => "say in one or two sentences how it follows from its parents",
        "rationale" => "say why it is needed",
        "class" => "one of functional, performance, interface, constraint, quality",
        "verify" => "IDATS method(s): I, D, A, T or S",
        "criteria" => "state the acceptance criteria that verification must show",
        "comply" => "full, partial or none, with rationale",
        "source" => "name the STK (or source document and section) it came from",
        "priority" => "record the stakeholder's priority",
        "validate" => "state how the stakeholder will confirm the need is met",
        "group" => "function, performance, fit or form",
        "description" => "describe what the function does",
        "in" | "out" => "name the data items it consumes or produces",
        "kind" => "nominal, off-nominal, degraded or non-operational",
        "maturity" => "stub, skeleton, provisional, frozen or verified",
        "status" => "todo, doing, done or blocked",
        "see" => "name the items it delivers",
        _ => "add a value",
    }
}

pub fn has_tbx(v: &str) -> bool {
    v.contains("TBD") || v.contains("TBR")
}

/// The numeric value of an attribute such as `budget: 100`; anything else is
/// not a number and owes no roll-up.
fn number(v: &str) -> Option<f64> {
    v.trim().parse().ok()
}

pub fn check(p: &Project, strict: bool) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut add = |sev, code, item: Option<&Item>, file: &PathBuf, line, message: String| {
        out.push(Finding {
            severity: sev,
            code,
            item: item.map(|i| i.id.raw.clone()),
            file: file.clone(),
            line,
            message,
        })
    };

    for (file, issue) in &p.parse_issues {
        add(Severity::Error, "parse", None, file, issue.line, issue.message.clone());
    }

    let mut first: HashMap<&Id, &Item> = HashMap::new();
    let mut children: HashMap<&Id, Vec<&Item>> = HashMap::new();
    for i in p.items() {
        if let Some(prev) = first.get(&i.id) {
            add(
                Severity::Error,
                "duplicate-id",
                Some(i),
                &i.file,
                i.line,
                format!(
                    "{} is already defined at {}:{}; IDs are never reused, use `se item add` for a new one",
                    i.id,
                    prev.file.display(),
                    prev.line
                ),
            );
        } else {
            first.insert(&i.id, i);
        }
    }
    let index = first;
    let parents_of: Vec<(&Item, Vec<Id>)> = p.items().map(|i| (i, i.ids("from"))).collect();
    for (i, ps) in &parents_of {
        for pid in ps {
            if let Some((k, _)) = index.get_key_value(pid) {
                children.entry(k).or_default().push(i);
            }
        }
    }

    for i in p.items() {
        if i.id.prefix == "QST" {
            continue;
        }
        let Some(kind) = schema::kind(&i.id.prefix) else {
            add(
                Severity::Error,
                "unknown-prefix",
                Some(i),
                &i.file,
                i.line,
                format!(
                    "{}: prefix '{}' is not declared; use a declared prefix or declare it in the SEMP",
                    i.id, i.id.prefix
                ),
            );
            continue;
        };
        let line_of = |key: &str| i.attr(key).map_or(i.line, |a| a.line);

        // A `retired:` line with no reason retires nothing: the item stays
        // live, and the blank line is itself an error.
        if i.get("retired").is_some_and(|r| r.trim().is_empty()) {
            add(
                Severity::Error,
                "blank-retired",
                Some(i),
                &i.file,
                line_of("retired"),
                format!("{}: `retired:` is blank; record why the item was retired, or remove the line", i.id),
            );
        }

        if !i.is_retired() {
            for req in kind.required {
                let present = req.split('|').any(|k| i.get(k).is_some_and(|v| !v.trim().is_empty()));
                if !present {
                    let key = req.split('|').next().unwrap();
                    let alts = req.replace('|', ":` or `");
                    add(
                        Severity::Error,
                        "missing-attr",
                        Some(i),
                        &i.file,
                        i.line,
                        format!("{} ({}) needs `{alts}:`: {}", i.id, kind.name, hint(key)),
                    );
                }
            }
        }

        // from: links
        let raw_from = i.list("from");
        for entry in &raw_from {
            let Some(pid) = Id::parse(entry) else {
                add(
                    Severity::Error,
                    "bad-link",
                    Some(i),
                    &i.file,
                    line_of("from"),
                    format!("{}: `from:` entry '{entry}' is not an item ID; put documents in `source:`", i.id),
                );
                continue;
            };
            match index.get(&pid) {
                None => add(
                    Severity::Error,
                    "broken-link",
                    Some(i),
                    &i.file,
                    line_of("from"),
                    format!("{}: `from:` names {pid}, which does not exist; fix the ID or add the item", i.id),
                ),
                Some(parent) => {
                    // a nested system's input may derive from the allocating system's SSR
                    let nested = i.id.prefix == "SSR"
                        && pid.prefix == "SSR"
                        && Project::child_of(&i.file) != Project::child_of(&parent.file);
                    if kind.domain != Domain::Record && !nested && !kind.parents.contains(&pid.prefix.as_str()) {
                        add(
                            Severity::Error,
                            "link-direction",
                            Some(i),
                            &i.file,
                            line_of("from"),
                            format!(
                                "{}: a {} cannot derive from {} ({}); allowed parents: {}",
                                i.id,
                                i.id.prefix,
                                pid,
                                pid.prefix,
                                kind.parents.join(", ")
                            ),
                        );
                    }
                    if parent.is_retired() && !i.is_retired() {
                        add(
                            Severity::Warning,
                            "retired-parent",
                            Some(i),
                            &i.file,
                            line_of("from"),
                            format!("{}: parent {pid} is retired; re-derive or retire this item", i.id),
                        );
                    }
                }
            }
        }
        if kind.domain != Domain::Record
            && !raw_from.is_empty()
            && i.get("derivation").is_none_or(|v| v.trim().is_empty())
        {
            add(
                Severity::Error,
                "missing-derivation",
                Some(i),
                &i.file,
                line_of("from"),
                format!("{} has `from:` but no `derivation:`: {}", i.id, hint("derivation")),
            );
        }

        if i.id.prefix == "DEC" && !i.is_retired() {
            // A TBD/TBR placeholder holds no alternative, criterion or choice.
            let has = |k: &str| i.get(k).is_some_and(|v| !v.trim().is_empty() && !has_tbx(v));
            let mut missing: Vec<&str> = Vec::new();
            if matches!(i.get("class").map(str::trim), Some("policy" | "scope")) {
                if !has("derivation") {
                    missing.push("`derivation:` giving the reason for its class");
                }
            } else {
                // Alternatives are `label, description` entries separated by
                // `;`; `chosen:` names either a whole entry or its label, and
                // one listed twice is one alternative, not two.
                let alts: Vec<&str> = i.get("candidates").map_or(Vec::new(), |v| {
                    v.split(';').map(str::trim).filter(|c| !c.is_empty() && !has_tbx(c)).collect()
                });
                if alts.iter().copied().collect::<HashSet<_>>().len() < 2 {
                    missing.push("`candidates:` with at least two different alternatives");
                }
                if !has("criteria") {
                    missing.push("`criteria:`");
                }
                if !i.get("approved").is_some_and(|a| first_word(a).eq_ignore_ascii_case("yes")) {
                    missing.push("`approved: yes` for the weights");
                }
                match i.get("chosen").map(str::trim).filter(|v| !v.is_empty() && !has_tbx(v)) {
                    None => missing.push("`chosen:`"),
                    Some(c) => {
                        if !alts.iter().any(|a| *a == c || a.split(',').next().is_some_and(|l| l.trim() == c)) {
                            missing.push("`chosen:` naming one of its `candidates:`");
                        }
                    }
                }
            }
            if !missing.is_empty() {
                add(
                    Severity::Error,
                    "incomplete-decision",
                    Some(i),
                    &i.file,
                    i.line,
                    format!("{} is missing {}", i.id, missing.join(", ")),
                );
            }
        }

        // measurable requirements carry a predicate se can evaluate
        if let Some(src) = i.get("check").filter(|v| !has_tbx(v)) {
            if let Err(e) = crate::predicate::Predicate::parse(src) {
                add(
                    Severity::Error,
                    "bad-check",
                    Some(i),
                    &i.file,
                    line_of("check"),
                    format!("{}: `check:` {e}", i.id),
                );
            }
        } else if !i.is_retired()
            && i.get("class").is_some_and(|c| c.trim() == "performance")
            && i.get("check").is_none()
        {
            add(
                Severity::Error,
                "missing-check",
                Some(i),
                &i.file,
                i.line,
                format!(
                    "{}: performance requirements need `check:`, a predicate se evaluates, e.g. `check: p95(latency) <= 200 ms, n >= 100`",
                    i.id
                ),
            );
        }

        // other ID references
        for key in ["see", "after"] {
            for id in i.ids(key) {
                if !index.contains_key(&id) {
                    add(
                        Severity::Error,
                        "broken-link",
                        Some(i),
                        &i.file,
                        line_of(key),
                        format!("{}: `{key}:` names {id}, which does not exist", i.id),
                    );
                } else if key == "after" && id.prefix != "TSK" {
                    add(
                        Severity::Error,
                        "bad-link",
                        Some(i),
                        &i.file,
                        line_of(key),
                        format!("{}: `after:` must name tasks, not {id}", i.id),
                    );
                }
            }
        }

        if i.id.prefix == "NEED" {
            if let Some(src) = i.get("source") {
                let stk = Id::find_all(src).into_iter().find(|s| s.prefix == "STK");
                match stk {
                    None => add(
                        Severity::Error,
                        "need-source",
                        Some(i),
                        &i.file,
                        line_of("source"),
                        format!("{}: `source:` must name the STK the need came from", i.id),
                    ),
                    Some(s) if !index.contains_key(&s) => add(
                        Severity::Error,
                        "broken-link",
                        Some(i),
                        &i.file,
                        line_of("source"),
                        format!("{}: `source:` names {s}, which does not exist", i.id),
                    ),
                    _ => {}
                }
            }
            for q in i.ids("question") {
                let answered = index.get(&q).is_some_and(|x| x.get("answer").is_some_and(|a| !a.trim().is_empty()));
                if !answered {
                    add(
                        Severity::Error,
                        "need-unanswered",
                        Some(i),
                        &i.file,
                        line_of("question"),
                        format!("{}: cites {q}, which has no answer; answer the question first", i.id),
                    );
                }
            }
            if i.get("status").is_some_and(|s| s.trim() == "validated")
                && i.get("played-back").is_none_or(|v| v.trim() != "yes")
            {
                add(
                    Severity::Error,
                    "need-not-played-back",
                    Some(i),
                    &i.file,
                    line_of("status"),
                    format!("{}: validated before playback; run `se need playback {}` first", i.id, i.id),
                );
            }
            if SHALL.is_match(&i.body) || SHALL.is_match(&i.title) {
                add(
                    Severity::Error,
                    "need-shall",
                    Some(i),
                    &i.file,
                    i.line,
                    format!(
                        "{}: needs have no \"shall\"; phrase it as \"The stakeholders need the system to ...\"",
                        i.id
                    ),
                );
            }
        }

        // enumerated values
        for a in &i.attrs {
            if has_tbx(&a.value) {
                continue;
            }
            let allowed: Option<&[&str]> = match (a.key.as_str(), i.id.prefix.as_str()) {
                ("kind", "SCN") => Some(&["nominal", "off-nominal", "degraded", "non-operational"]),
                ("kind", "STR" | "SYR" | "DR" | "SSR") => Some(&["constraint", "budget", "interface"]),
                ("status", "TSK") | ("comply", _) => schema::allowed_values(&a.key),
                ("status", _) => None,
                ("class", "DEC") => Some(&["policy", "scope"]),
                (k, _) => schema::allowed_values(k),
            };
            let Some(allowed) = allowed else { continue };
            let values: Vec<&str> = if a.key == "verify" {
                crate::item::split_list(&a.value)
            } else {
                a.value.split_whitespace().next().into_iter().collect()
            };
            for v in values {
                if !allowed.contains(&v) {
                    add(
                        Severity::Error,
                        "bad-value",
                        Some(i),
                        &i.file,
                        a.line,
                        format!("{}: `{}: {v}` is not valid; use one of {}", i.id, a.key, allowed.join(", ")),
                    );
                }
            }
        }

        // A live defect whose cause is systemic closes only by naming the
        // file that holds the check for its class (STR-010). One-off and
        // retired defects owe no check.
        let enforced = i.get("enforced").map(crate::item::split_list).filter(|ps| !ps.is_empty());
        if i.id.prefix == "DEF"
            && !i.is_retired()
            && i.get("systemic").is_some_and(|v| v.trim() == "yes")
            && enforced.is_none()
        {
            add(
                Severity::Error,
                "unenforced-defect",
                Some(i),
                &i.file,
                line_of("systemic"),
                format!(
                    "{}: `systemic: yes` needs `enforced:` naming the file that holds the check for this class of defect",
                    i.id
                ),
            );
        }
        if let Some(paths) = enforced {
            for f in paths {
                // A path from the filesystem root, or a directory, holds no
                // check: only a relative path to an existing file does.
                let why = if Path::new(f).is_absolute() {
                    format!(
                        "{}: `enforced:` names {f}, which is not relative to the project; name a path from the project root",
                        i.id
                    )
                } else if !p.root.join(f).exists() {
                    format!(
                        "{}: `enforced:` names {f}, which does not exist; point it at the file holding the check",
                        i.id
                    )
                } else if !p.root.join(f).is_file() {
                    format!(
                        "{}: `enforced:` names {f}, which is not a file holding the check; point it at the file",
                        i.id
                    )
                } else {
                    continue;
                };
                add(Severity::Error, "enforced-missing", Some(i), &i.file, line_of("enforced"), why);
            }
        }

        // `inspects:` names the files a signed record is judged against, so a
        // pattern matching no file would pin the signature to no code at all.
        // Only a file counts, by the same expansion the scoped fingerprint
        // uses, so a pattern naming a directory or a name that is no file
        // matches nothing.
        for pat in i.list("inspects") {
            if git::scoped_files(&p.root, &[pat]).is_empty() {
                add(
                    Severity::Error,
                    "inspects-empty",
                    Some(i),
                    &i.file,
                    line_of("inspects"),
                    format!("{}: `inspects: {pat}` matches no file in the project; name a file that exists", i.id),
                );
            }
        }

        // A live high risk closes only by naming the controls that hold
        // it (STR-033). Lower-severity risks stay tracked without one,
        // and retired risks owe nothing. A TBD/TBR placeholder names no
        // control, so it counts as no mitigation.
        if i.id.prefix == "RSK"
            && !i.is_retired()
            && i.get("severity").is_some_and(|s| s.trim() == "high")
            && i.get("mitigation").is_none_or(|m| m.trim().is_empty() || has_tbx(m))
        {
            add(
                Severity::Error,
                "unmitigated-risk",
                Some(i),
                &i.file,
                line_of("mitigation"),
                format!("{}: `severity: high` needs `mitigation:` naming the controls that hold the risk", i.id),
            );
        }

        // A live assumption a named gate still relies on after that gate
        // passed owes its confirmation (STR-033); the reliance is recorded
        // on the assumption as `relied-on-after: <gate>`. Confirmed and
        // retired assumptions owe nothing.
        if i.id.prefix == "ASM"
            && !i.is_retired()
            && i.get("relied-on-after").is_some_and(|g| !g.trim().is_empty())
            && i.get("status").is_none_or(|s| s.trim() != "confirmed")
        {
            let gate = i.get("relied-on-after").unwrap_or_default().trim();
            add(
                Severity::Gap,
                "unconfirmed-assumption",
                Some(i),
                &i.file,
                line_of("relied-on-after"),
                format!(
                    "{}: the {gate} gate passed and still relies on this assumption; confirm it with its method and set `status: confirmed`, or retire the reliance",
                    i.id
                ),
            );
        }

        // gaps
        if strict && !kind.derived_into.is_empty() && !i.is_retired() && i.get("unallocated").is_none() {
            let derived = children
                .get(&i.id)
                .is_some_and(|cs| cs.iter().any(|c| kind.derived_into.contains(&c.id.prefix.as_str())));
            if !derived {
                add(
                    Severity::Gap,
                    "underived",
                    Some(i),
                    &i.file,
                    i.line,
                    format!(
                        "{} is not derived into any {} yet; derive it, or record `unallocated:` with a reason",
                        i.id,
                        kind.derived_into.join(" or ")
                    ),
                );
            }
        }
    }

    // Budget roll-up (STR-025): a numeric `budget:` on an item in
    // requirements.md or design.md is allocated across the children that
    // derive from it through `from:`; the children together may not exceed
    // the parent, so an overrun surfaces here, not at integration. Children
    // that sum within the parent, or exactly to it, owe nothing. A child
    // budget that is not a number is warned about whatever the parent's own
    // budget holds, so it never leaves the roll-up silently.
    for i in p.items() {
        if i.is_retired() || !(i.file.ends_with("se/requirements.md") || i.file.ends_with("se/design.md")) {
            continue;
        }
        for c in children.get(&i.id).into_iter().flatten().filter(|c| !c.is_retired()) {
            if let Some(b) = c.get("budget").filter(|b| number(b).is_none()) {
                add(
                    Severity::Warning,
                    "budget-not-numeric",
                    Some(c),
                    &c.file,
                    c.attr("budget").map_or(c.line, |a| a.line),
                    format!(
                        "{}: budget `{}` is not a number, so it is left out of the roll-up of {}",
                        c.id,
                        b.trim(),
                        i.id
                    ),
                );
            }
        }
        let Some(total) = i.get("budget").and_then(number) else { continue };
        let parts: Vec<(&Id, f64)> = children
            .get(&i.id)
            .into_iter()
            .flatten()
            .filter(|c| !c.is_retired())
            .filter_map(|c| c.get("budget").and_then(number).map(|v| (&c.id, v)))
            .collect();
        if parts.is_empty() {
            continue;
        }
        let sum: f64 = parts.iter().map(|(_, v)| *v).sum();
        if sum > total + 1e-9 * total.abs().max(sum.abs()).max(1.0) {
            let names: Vec<String> = parts.iter().map(|(id, v)| format!("{id} ({v})")).collect();
            add(
                Severity::Error,
                "budget-exceeded",
                Some(i),
                &i.file,
                i.attr("budget").map_or(i.line, |a| a.line),
                format!("{}: children {} sum to {sum}, exceeding the budget of {total}", i.id, names.join(" + ")),
            );
        }
    }

    // Systems of interest (STR-022): a parent records the child system a
    // requirement is allocated to with `alloc: <child>`, and the child
    // carries it as an input requirement deriving from the parent through
    // `from:` in its own `se/` tree. Each child's input requirements are
    // exactly the set allocated to it: a requirement allocated to a child
    // but missing from it, and an input requirement the parent allocated
    // elsewhere, are errors. Retired items are records, not inputs, and a
    // retired allocation owes the child nothing.
    let mut child_items: HashMap<String, Vec<&Item>> = HashMap::new();
    for i in p.items() {
        if let Some(child) = Project::child_of(&i.file) {
            child_items.entry(child).or_default().push(i);
        }
    }
    let mut allocated: HashMap<&Id, Vec<String>> = HashMap::new();
    for i in p.items() {
        let Some(v) = i.get("alloc") else { continue };
        let base = Project::child_of(&i.file);
        let names: Vec<String> = v
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|c| !c.is_empty())
            .map(|c| match &base {
                Some(b) => format!("{b}/{c}"),
                None => c.to_owned(),
            })
            .collect();
        if !names.is_empty() {
            allocated.insert(&i.id, names);
        }
    }
    let mut allocs: Vec<(&Id, &str)> =
        allocated.iter().flat_map(|(id, cs)| cs.iter().map(move |c| (*id, c.as_str()))).collect();
    allocs.sort();
    for (id, child) in allocs {
        let Some(parent) = index.get(id).copied() else { continue };
        if parent.is_retired() {
            continue;
        }
        let carried =
            child_items.get(child).is_some_and(|is| is.iter().any(|i| !i.is_retired() && i.ids("from").contains(id)));
        if !carried {
            add(
                Severity::Error,
                "missing-allocation",
                Some(parent),
                &parent.file,
                parent.line,
                format!(
                    "{} is allocated to {}, which carries no input requirement deriving from it; add the child's input or move the allocation",
                    id, child
                ),
            );
        }
    }
    let mut children: Vec<&str> = child_items.keys().map(String::as_str).collect();
    children.sort();
    for child in children {
        for &i in &child_items[child] {
            if i.is_retired() {
                continue;
            }
            for pid in i.ids("from") {
                let Some(parent) = index.get(&pid).copied() else { continue };
                // an input derives from outside the child's own tree
                if Project::child_of(&parent.file).as_deref() == Some(child) {
                    continue;
                }
                if allocated.get(&pid).is_some_and(|cs| cs.iter().any(|c| c == child)) {
                    continue;
                }
                let line = i.attr("from").map_or(i.line, |a| a.line);
                match allocated.get(&pid).map(|cs| cs.join(", ")) {
                    Some(other) => add(
                        Severity::Error,
                        "unallocated-input",
                        Some(i),
                        &i.file,
                        line,
                        format!(
                            "{} in {} derives from {}, which the parent allocated to {}; a child carries exactly the requirements allocated to it",
                            i.id, child, pid, other
                        ),
                    ),
                    None => add(
                        Severity::Error,
                        "unallocated-input",
                        Some(i),
                        &i.file,
                        line,
                        format!(
                            "{} in {} derives from {}, which the parent has allocated to no child system; allocate it or drop the input",
                            i.id, child, pid
                        ),
                    ),
                }
            }
        }
    }

    // Tailoring (STR-030): every project's `## Tailoring` table carries a row
    // for every process in the default list (written down once in se's own
    // table), and any row marking a process not applied (How N/A) records the
    // reason.
    let loaded = plan::Plan::load(&p.root);
    if let Err(e) = &loaded {
        add(
            Severity::Error,
            "plan-unreadable",
            None,
            &PathBuf::from(PLAN_FILE),
            1,
            format!("{e}; the tailoring and lifecycle checks cannot run"),
        );
    }
    if let Ok(semp) = loaded {
        let rows = semp.tailoring().unwrap_or_default();
        let file = PathBuf::from(PLAN_FILE);
        if let Some(tag) = crate::git::latest_baseline(&p.root)
            && let Some(src) = crate::git::show(&p.root, &tag, Path::new(PLAN_FILE))
        {
            let key = |r: &[plan::Tailoring]| -> Vec<(String, String, String)> {
                r.iter().map(|t| (t.process.clone(), t.how.clone(), t.reason.clone())).collect()
            };
            let before = plan::Plan::parse(&src).tailoring();
            let before = before.unwrap_or_else(|| rows.clone());
            if key(&before) != key(&rows) && !crate::change::approves_path(p, PLAN_FILE) {
                add(
                    Severity::Error,
                    "tailoring-change",
                    None,
                    &file,
                    semp.section_line("Tailoring").unwrap_or(1),
                    format!(
                        "`## Tailoring` in {PLAN_FILE} changed after the baseline; it changes only through a CHG approved by the owner that cites {PLAN_FILE}"
                    ),
                );
            }
        }
        let heading = semp.section_line("Tailoring").unwrap_or(1);
        for process in plan::default_processes() {
            if !rows.iter().any(|r| r.process.eq_ignore_ascii_case(&process)) {
                add(
                    Severity::Error,
                    "untailored-process",
                    None,
                    &file,
                    heading,
                    format!(
                        "{process} has no row in `## Tailoring`; say how the project applies it, or mark it N/A with the reason"
                    ),
                );
            }
        }
        for r in &rows {
            if r.how.eq_ignore_ascii_case("N/A") && r.reason.is_empty() {
                add(
                    Severity::Error,
                    "tailoring-reason",
                    None,
                    &file,
                    r.line,
                    format!(
                        "{} is not applied (N/A) without a reason; record why the project does without it",
                        r.process
                    ),
                );
            }
        }

        // Lifecycle (STR-029): the stages the plan names come from the
        // recognised lifecycle and appear in order, and the project only
        // stands on (or moves past) a stage once the gate closing every stage
        // before it has passed.
        let stages = semp.lifecycle().unwrap_or_default();
        let mut seen: Option<(usize, &plan::Stage)> = None;
        let mut stages_seen: Vec<usize> = Vec::new();
        for s in &stages {
            let Some(at) = plan::lifecycle_stage(&s.name) else {
                add(
                    Severity::Error,
                    "unknown-stage",
                    None,
                    &file,
                    s.line,
                    format!(
                        "stage '{}' is not one of the recognised lifecycle stages ({}); a plan names its stages from problem definition, requirements and design, integration, verification, transition and validation",
                        s.name,
                        plan::LIFECYCLE.join(", ")
                    ),
                );
                continue;
            };
            if !s.status.is_empty() && !["passed", "failed", "current"].iter().any(|v| s.status.eq_ignore_ascii_case(v))
            {
                add(
                    Severity::Error,
                    "unknown-stage-status",
                    None,
                    &file,
                    s.line,
                    format!(
                        "stage '{}' has status '{}', which is not recognised; use passed, failed, current or leave it empty",
                        s.name, s.status
                    ),
                );
            }
            if stages_seen.contains(&at) {
                add(
                    Severity::Error,
                    "duplicate-stage",
                    None,
                    &file,
                    s.line,
                    format!("stage '{}' is a duplicate; each lifecycle stage appears once", s.name),
                );
                continue;
            }
            stages_seen.push(at);
            if let Some((before, prev)) = seen
                && at <= before
            {
                add(
                    Severity::Error,
                    "stage-order",
                    None,
                    &file,
                    s.line,
                    format!(
                        "stage '{}' follows '{}' but the named stages must appear in lifecycle order: {}",
                        s.name,
                        prev.name,
                        plan::LIFECYCLE.join(" -> ")
                    ),
                );
            }
            seen = Some((at, s));
        }
        for (n, s) in stages.iter().enumerate() {
            let moved = s.status.eq_ignore_ascii_case("passed") || s.status.eq_ignore_ascii_case("current");
            if !moved {
                continue;
            }
            if let Some(blocker) = stages[..n].iter().find(|b| !b.status.eq_ignore_ascii_case("passed")) {
                add(
                    Severity::Error,
                    "stage-gate-blocked",
                    None,
                    &file,
                    s.line,
                    format!(
                        "stage '{}' is {} but the gate closing '{}' ({}) has not passed; a gate that has not passed, or has failed, blocks the move to the next stage",
                        s.name, s.status, blocker.name, blocker.gate
                    ),
                );
            }
        }
    }

    // Duplicate titles: the failure mode behind DEF-001 (retried scripts
    // recording the same item twice). Retired items may share a title.
    let mut titles: HashMap<(Option<String>, &str, String), &Id> = HashMap::new();
    let mut dupes: Vec<(&Item, &Id)> = Vec::new();
    for i in p.items() {
        if i.is_retired() || i.title.trim().is_empty() {
            continue;
        }
        let key = (Project::child_of(&i.file), i.id.prefix.as_str(), i.title.trim().to_lowercase());
        match titles.get(&key) {
            Some(first) => dupes.push((i, first)),
            None => {
                titles.insert(key, &i.id);
            }
        }
    }
    for (i, first) in dupes {
        add(
            Severity::Error,
            "duplicate-title",
            Some(i),
            &i.file,
            i.line,
            format!(
                "{} repeats the title of an earlier {} item; give the item a distinct title, items are never interchangeable",
                i.id, first.prefix
            ),
        );
    }

    for cycle in after_cycles(p) {
        let i = index[&cycle[0]];
        let names: Vec<String> = cycle.iter().map(|c| c.raw.clone()).collect();
        add(
            Severity::Error,
            "after-cycle",
            Some(i),
            &i.file,
            i.line,
            format!("task order has a cycle: {}; remove one `after:` link", names.join(" -> ")),
        );
    }

    // Change control on baselined items (STR-019, STR-040) runs inside the
    // check so `se gate` judges a change made outside se through the same
    // findings as `se check`.
    out.extend(crate::change::findings(p));

    out.sort_by(|a, b| (a.severity, &a.file, a.line).cmp(&(b.severity, &b.file, b.line)));
    out
}

/// One representative cycle per strongly connected group of `after:` links.
fn after_cycles(p: &Project) -> Vec<Vec<Id>> {
    let edges: HashMap<Id, Vec<Id>> =
        p.items().filter(|i| i.id.prefix == "TSK").map(|i| (i.id.clone(), i.ids("after"))).collect();
    let mut done: HashSet<Id> = HashSet::new();
    let mut cycles = Vec::new();
    let mut keys: Vec<&Id> = edges.keys().collect();
    keys.sort();
    for start in keys {
        let mut stack = vec![start.clone()];
        let mut on: HashSet<Id> = HashSet::from([start.clone()]);
        if let Some(c) = dfs(start, &edges, &mut stack, &mut on, &mut done) {
            cycles.push(c);
        }
    }
    cycles
}

fn dfs(
    n: &Id,
    e: &HashMap<Id, Vec<Id>>,
    stack: &mut Vec<Id>,
    on: &mut HashSet<Id>,
    done: &mut HashSet<Id>,
) -> Option<Vec<Id>> {
    if done.contains(n) {
        return None;
    }
    for m in e.get(n).into_iter().flatten() {
        if on.contains(m) {
            let pos = stack.iter().position(|x| x == m).unwrap();
            let mut c = stack[pos..].to_vec();
            c.push(m.clone());
            done.extend(stack.iter().cloned());
            return Some(c);
        }
        stack.push(m.clone());
        on.insert(m.clone());
        let r = dfs(m, e, stack, on, done);
        stack.pop();
        on.remove(m);
        if r.is_some() {
            return r;
        }
    }
    done.insert(n.clone());
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(files: &[(&str, &str)]) -> Project {
        let dir = std::env::temp_dir().join(format!("se-dup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("se")).unwrap();
        for (name, src) in files {
            std::fs::write(dir.join(format!("se/{name}")), src).unwrap();
        }
        Project::load(&dir).unwrap()
    }

    #[test]
    #[allow(non_snake_case)]
    fn test_DEF_001_duplicate_titles_rejected() {
        let p = project(&[(
            "requirements.md",
            "# R

## STR-001 Add numbers
derivation: d
rationale: r
class: functional
comply: full

The system shall add.

## STR-002 Add numbers
derivation: d
rationale: r
class: functional
comply: full

The system shall also add.
",
        )]);
        let fs = check(&p, false);
        assert!(fs.iter().any(|f| f.code == "duplicate-title" && f.item.as_deref() == Some("STR-002")), "{fs:?}");

        let p = project(&[(
            "requirements.md",
            "# R

## STR-001 Add numbers
derivation: d
rationale: r
class: functional
comply: full

The system shall add.

## STR-002 Add strings
derivation: d
rationale: r
class: functional
comply: full

The system shall join.
",
        )]);
        assert!(!check(&p, false).iter().any(|f| f.code == "duplicate-title"));
        let _ = std::fs::remove_dir_all(std::env::temp_dir().join(format!("se-dup-{}", std::process::id())));
    }

    /// STR-010: a systemic defect closes only with `enforced:` naming an
    /// existing file that holds the check for the class.
    #[test]
    #[allow(non_snake_case)]
    fn test_STR_010_systemic_defect_closes_only_with_a_named_check() {
        let dir = std::env::temp_dir().join(format!("se-str010-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("se")).unwrap();
        std::fs::create_dir_all(dir.join("tests")).unwrap();
        std::fs::write(dir.join("tests/export.rs"), "").unwrap();
        let load = |src: &str| {
            std::fs::write(dir.join("se/changes.md"), src).unwrap();
            Project::load(&dir).unwrap()
        };
        let flags = |p: &Project| {
            check(p, false).into_iter().filter(|f| f.item.as_deref() == Some("DEF-001")).collect::<Vec<_>>()
        };

        // names an existing file: the defect closes
        let fs = flags(&load(
            "# Changes\n\n## DEF-001 Duplicate titles\nsystemic: yes\nenforced: tests/export.rs\n\nThe class is closed.\n",
        ));
        assert!(fs.is_empty(), "a systemic defect naming an existing check closes: {fs:?}");

        // no `enforced:` at all
        let fs = flags(&load("# Changes\n\n## DEF-001 Duplicate titles\nsystemic: yes\n\nNo check is named.\n"));
        assert!(
            fs.iter().any(|f| f.code == "unenforced-defect"),
            "a live systemic defect without `enforced:` cannot close: {fs:?}"
        );

        // names a file that is not in the repository
        let fs = flags(&load(
            "# Changes\n\n## DEF-001 Duplicate titles\nsystemic: yes\nenforced: checks/duplicate_titles.rs\n\nThe file is missing.\n",
        ));
        assert!(
            fs.iter().any(|f| f.code == "enforced-missing" && f.message.contains("checks/duplicate_titles.rs")),
            "a systemic defect naming a missing file cannot close: {fs:?}"
        );

        // retired, and not systemic: neither owes a check
        let fs = flags(&load(
            "# Changes\n\n## DEF-001 Duplicate titles\nsystemic: yes\nretired: duplicate\n\nSuperseded.\n",
        ));
        assert!(fs.is_empty(), "a retired systemic defect owes no check: {fs:?}");
        let fs = flags(&load("# Changes\n\n## DEF-001 Label typo in one export\n\nA one-off defect.\n"));
        assert!(fs.is_empty(), "a one-off defect owes no check: {fs:?}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// STR-033: a live high risk closes only by naming its mitigation, and a
    /// live assumption a passed gate still relies on closes only by
    /// confirmation.
    #[test]
    #[allow(non_snake_case)]
    fn test_STR_033_risks_and_assumptions_track_to_closure() {
        let dir = std::env::temp_dir().join(format!("se-str033-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("se")).unwrap();
        let load = |src: &str| {
            std::fs::write(dir.join("se/dareo.md"), src).unwrap();
            Project::load(&dir).unwrap()
        };
        let flags = |p: &Project, id: &str| {
            check(p, false).into_iter().filter(|f| f.item.as_deref() == Some(id)).collect::<Vec<_>>()
        };

        // a live high risk that names its controls, and an assumption no gate
        // relies on: both close
        let fs = flags(
            &load(
                "# Dareo\n\n## RSK-001 Export writes a partial file\nseverity: high\nmitigation: Write to a temporary file and rename on success.\n\nHeld by the rename.\n",
            ),
            "RSK-001",
        );
        assert!(fs.is_empty(), "a high risk with a mitigation closes: {fs:?}");
        let fs = flags(
            &load("# Dareo\n\n## ASM-001 Export stays under 10 MB\nstatus: open\n\nTo be confirmed by measuring.\n"),
            "ASM-001",
        );
        assert!(fs.is_empty(), "an assumption no gate relies on closes: {fs:?}");

        // a live high risk with no mitigation, and one whose line is blank
        let fs = flags(
            &load("# Dareo\n\n## RSK-001 Export writes a partial file\nseverity: high\n\nNo controls are named.\n"),
            "RSK-001",
        );
        assert!(
            fs.iter().any(|f| f.code == "unmitigated-risk" && f.message.contains("mitigation")),
            "a live high risk without a mitigation cannot close: {fs:?}"
        );
        let fs = flags(
            &load(
                "# Dareo\n\n## RSK-001 Export writes a partial file\nseverity: high\nmitigation:\n\nThe line is blank.\n",
            ),
            "RSK-001",
        );
        assert!(
            fs.iter().any(|f| f.code == "unmitigated-risk"),
            "a live high risk with a blank mitigation cannot close: {fs:?}"
        );

        // lower severity, and retired, risks owe no mitigation
        let fs = flags(
            &load("# Dareo\n\n## RSK-001 Export writes a partial file\nseverity: medium\n\nNo controls yet.\n"),
            "RSK-001",
        );
        assert!(fs.is_empty(), "a medium risk stays tracked without a mitigation: {fs:?}");
        let fs = flags(
            &load(
                "# Dareo\n\n## RSK-001 Export writes a partial file\nseverity: high\nretired: recorded twice\n\nSuperseded.\n",
            ),
            "RSK-001",
        );
        assert!(fs.is_empty(), "a retired risk owes no mitigation: {fs:?}");

        // a live unconfirmed assumption a passed gate still relies on
        let fs = flags(
            &load(
                "# Dareo\n\n## ASM-001 Harness runs the gate faithfully\nstatus: open\nrelied-on-after: full\n\nThe full gate passed and is still trusted.\n",
            ),
            "ASM-001",
        );
        assert!(
            fs.iter().any(|f| f.code == "unconfirmed-assumption" && f.severity == Severity::Gap),
            "a live assumption a passed gate relies on cannot close unconfirmed: {fs:?}"
        );

        // confirmed, and retired, assumptions owe nothing
        let fs = flags(
            &load(
                "# Dareo\n\n## ASM-001 Harness runs the gate faithfully\nstatus: confirmed\nrelied-on-after: full\n\nConfirmed by the first full run.\n",
            ),
            "ASM-001",
        );
        assert!(fs.is_empty(), "a confirmed assumption closes: {fs:?}");
        let fs = flags(
            &load(
                "# Dareo\n\n## ASM-001 Harness runs the gate faithfully\nstatus: open\nrelied-on-after: full\nretired: recorded twice\n\nSuperseded.\n",
            ),
            "ASM-001",
        );
        assert!(fs.is_empty(), "a retired assumption owes no confirmation: {fs:?}");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
