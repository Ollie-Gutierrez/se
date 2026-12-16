//! Item types, their files, allowed parents and required attributes.
//!
//! These are the defaults from spec 4.3, 4.6 and 8.2. The SEMP's `## Layers`
//! and `## Records` tables override them (M6).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Domain {
    Problem,
    Logical,
    Physical,
    Record,
}

#[derive(Debug, Clone)]
pub struct Kind {
    pub prefix: &'static str,
    pub name: &'static str,
    pub file: &'static str,
    pub domain: Domain,
    /// Prefixes `from:` may name. Empty for records means any item.
    pub parents: &'static [&'static str],
    /// Required attributes; `a|b` means either.
    pub required: &'static [&'static str],
    /// Prefixes at least one of which should derive from this item (gap with `--strict`).
    pub derived_into: &'static [&'static str],
}

use Domain::*;

const fn k(
    prefix: &'static str,
    name: &'static str,
    file: &'static str,
    domain: Domain,
    parents: &'static [&'static str],
    required: &'static [&'static str],
    derived_into: &'static [&'static str],
) -> Kind {
    Kind {
        prefix,
        name,
        file,
        domain,
        parents,
        required,
        derived_into,
    }
}

const REQ: &[&str] = &["from", "rationale", "class", "verify", "criteria"];

pub const KINDS: &[Kind] = &[
    k(
        "PTO",
        "problem, threat or opportunity",
        "problem.md",
        Problem,
        &[],
        &[],
        &["MGO"],
    ),
    k(
        "MGO",
        "mission, goal or objective",
        "problem.md",
        Problem,
        &["PTO", "MGO"],
        &[],
        &["MOE"],
    ),
    k(
        "MOE",
        "measure of effectiveness",
        "problem.md",
        Problem,
        &["MGO"],
        &["from", "criteria"],
        &[],
    ),
    k(
        "STK",
        "stakeholder",
        "stakeholders.md",
        Problem,
        &[],
        &["interest", "influence"],
        &[],
    ),
    k(
        "SCN",
        "scenario",
        "scenarios.md",
        Problem,
        &["NEED", "MGO"],
        &["kind", "actors", "trigger", "pre", "success"],
        &[],
    ),
    k(
        "NEED",
        "stakeholder need",
        "needs.md",
        Problem,
        &["MGO", "NEED"],
        &["source", "rationale", "priority", "validate", "group"],
        &["STR"],
    ),
    k(
        "STR",
        "stakeholder requirement",
        "requirements.md",
        Problem,
        &["NEED"],
        &[
            "from|source",
            "rationale",
            "class",
            "verify",
            "criteria",
            "comply",
        ],
        &["FN", "SYR"],
    ),
    k(
        "FN",
        "function",
        "functions.md",
        Logical,
        &["STR", "FN"],
        &["from|source", "description", "in", "out"],
        &["SYR"],
    ),
    k(
        "SYR",
        "system requirement",
        "requirements.md",
        Logical,
        &["STR", "FN", "DEC"],
        REQ,
        &[],
    ),
    k(
        "EL",
        "element",
        "design.md",
        Physical,
        &["SYR", "DR", "FN", "EL"],
        &["from"],
        &[],
    ),
    k(
        "IF",
        "interface",
        "interfaces.md",
        Physical,
        &["SYR", "DR", "STR"],
        &[
            "between", "provider", "consumer", "maturity", "verify", "criteria",
        ],
        &[],
    ),
    k(
        "DR",
        "design requirement",
        "design.md",
        Physical,
        &["SYR", "DR", "DEC", "IF"],
        REQ,
        &[],
    ),
    k(
        "SSR",
        "subsystem requirement",
        "requirements.md",
        Problem,
        &["SYR", "DR", "IF"],
        &["from"],
        &[],
    ),
    k("DEC", "decision", "decisions.md", Record, &[], &[], &[]),
    k("ANA", "analysis", "analysis.md", Record, &[], &[], &[]),
    k("DEP", "dependency", "dareo.md", Record, &[], &[], &[]),
    k("ASM", "assumption", "dareo.md", Record, &[], &[], &[]),
    k("RSK", "risk", "dareo.md", Record, &[], &[], &[]),
    k("EXC", "exclusion", "dareo.md", Record, &[], &[], &[]),
    k("OPP", "opportunity", "dareo.md", Record, &[], &[], &[]),
    k("DEF", "defect", "changes.md", Record, &[], &[], &[]),
    k("CHG", "change request", "changes.md", Record, &[], &[], &[]),
    k("ACT", "review action", "actions.md", Record, &[], &[], &[]),
    k(
        "TSK",
        "task",
        "tasks.md",
        Record,
        &[],
        &["see", "status"],
        &[],
    ),
];

pub fn kind(prefix: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.prefix == prefix)
}

/// Allowed values for enumerated attributes. Values containing TBD/TBR are exempt.
pub fn allowed_values(key: &str) -> Option<&'static [&'static str]> {
    Some(match key {
        "verify" => &["I", "D", "A", "T", "S"],
        "class" => &[
            "functional",
            "performance",
            "interface",
            "constraint",
            "quality",
            "safety",
            "security",
            "reliability",
            "usability",
            "maintainability",
        ],
        "status" => &["todo", "doing", "done", "blocked"],
        "maturity" => &["stub", "skeleton", "provisional", "frozen", "verified"],
        "comply" => &["full", "partial", "none"],
        "key" | "critical" | "independent" | "existing" | "external" => &["yes", "no"],
        _ => return None,
    })
}

/// Files under `se/` that hold no items.
pub const NON_ITEM_FILES: &[&str] = &["semp.md", "progress.md", "glossary.md"];
/// Directories under `se/` that hold no items (nodes are walked separately).
pub const NON_ITEM_DIRS: &[&str] = &["views", "reviews", ".results", ".runs", ".spikes", "nodes"];
