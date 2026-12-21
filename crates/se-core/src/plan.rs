//! Minimal Project Plan reading: level-2 sections and Markdown tables (spec 8.3).
//! Full SEMP parsing arrives in M6; this covers what evidence and the
//! tailoring check need.

use std::path::Path;

pub const PLAN_FILE: &str = "se/project-plan.md";

/// se's own Project Plan: the one place the default process list is written
/// down, as the Process column of its `## Tailoring` table.
const OWN_PLAN: &str = include_str!("../../../se/project-plan.md");

pub struct Plan {
    src: String,
}

/// One row of the `## Tailoring` table: the process, how this project applies
/// it, and the reason it does not when How is N/A.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tailoring {
    pub line: usize,
    pub process: String,
    pub how: String,
    pub reason: String,
}

/// One row of the `## Lifecycle` (or `## Stages`) table: the stage, the gate
/// that closes it, and where the project stands — `passed`, `failed`,
/// `current` or empty (not reached).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stage {
    pub line: usize,
    pub name: String,
    pub gate: String,
    pub status: String,
}

/// The recognised systems engineering lifecycle (STR-029): the stages a
/// Project Plan may name in its `## Lifecycle` (or `## Stages`) table, in the
/// order they are run through.
pub const LIFECYCLE: [&str; 6] =
    ["Problem definition", "Requirements and design", "Integration", "Verification", "Transition", "Validation"];

/// Position of a stage name in the recognised lifecycle, matched without case.
pub fn lifecycle_stage(name: &str) -> Option<usize> {
    LIFECYCLE.iter().position(|s| s.eq_ignore_ascii_case(name.trim()))
}

/// Every process a project's `## Tailoring` table carries a row for.
pub fn default_processes() -> Vec<String> {
    processes(&Plan::parse(OWN_PLAN))
}

/// The named processes of a plan's `## Tailoring` table, in order; a blank
/// Process cell names nothing.
fn processes(plan: &Plan) -> Vec<String> {
    plan.tailoring().unwrap_or_default().into_iter().map(|t| t.process).filter(|p| !p.is_empty()).collect()
}

impl Plan {
    /// Missing Project Plan reads as empty, so defaults apply.
    pub fn load(root: &Path) -> std::io::Result<Plan> {
        match std::fs::read_to_string(root.join(PLAN_FILE)) {
            Ok(src) => {
                let plan = Plan { src };
                plan.red_check_patterns().map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
                Ok(plan)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Plan { src: String::new() }),
            Err(e) => Err(std::io::Error::new(e.kind(), format!("{PLAN_FILE} cannot be read: {e}"))),
        }
    }

    pub fn parse(src: &str) -> Plan {
        Plan { src: src.to_owned() }
    }

    /// Body of `## <title>` (case-insensitive), up to the next level-1 or level-2 heading.
    pub fn section(&self, title: &str) -> Option<String> {
        let (_, body) = self.section_lines(title)?;
        Some(body.into_iter().map(|(_, l)| l).collect::<Vec<_>>().join("\n"))
    }

    /// Extra setup-error patterns from the list items of `## Red check`; an
    /// invalid regex is an error.
    pub fn red_check_patterns(&self) -> Result<Vec<String>, String> {
        let mut out = Vec::new();
        for l in self.section("Red check").unwrap_or_default().lines() {
            let l = l.trim();
            let Some(p) = l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")) else { continue };
            let p = p.trim().trim_matches('`').to_owned();
            if p.is_empty() {
                continue;
            }
            if let Err(e) = regex::Regex::new(&p) {
                return Err(format!("{PLAN_FILE}: invalid pattern '{p}' in `## Red check`: {e}"));
            }
            out.push(p);
        }
        Ok(out)
    }

    /// Line of the `## <title>` heading, when the plan carries the section.
    pub fn section_line(&self, title: &str) -> Option<usize> {
        self.section_lines(title).map(|(n, _)| n)
    }

    /// Data rows of the first Markdown table in a section, cells trimmed, header and rule removed.
    pub fn table(&self, title: &str) -> Option<Vec<Vec<String>>> {
        Some(self.table_rows(title)?.into_iter().map(|(_, c)| c).collect())
    }

    /// Rows of the `## Tailoring` table (Process, How, Reason) with their lines;
    /// `None` when the plan has no such section.
    pub fn tailoring(&self) -> Option<Vec<Tailoring>> {
        Some(self.table_rows("Tailoring")?.into_iter().map(|(line, r)| Tailoring::new(line, r)).collect())
    }

    /// Rows of the `## Lifecycle` (or `## Stages`) table (Stage, Gate, Status)
    /// with their lines; `None` when the plan has neither section.
    pub fn lifecycle(&self) -> Option<Vec<Stage>> {
        let rows = self.table_rows("Lifecycle").or_else(|| self.table_rows("Stages"))?;
        Some(rows.into_iter().map(|(line, r)| Stage::new(line, r)).collect())
    }

    /// The `## <title>` section: its heading's line and its body lines with
    /// their numbers, up to the next level-1 or level-2 heading.
    fn section_lines(&self, title: &str) -> Option<(usize, Vec<(usize, &str)>)> {
        let mut out: Option<(usize, Vec<(usize, &str)>)> = None;
        for (n, line) in self.src.lines().enumerate() {
            let heading = line.strip_prefix("## ").or_else(|| line.strip_prefix("# ").map(|_| ""));
            if let Some(h) = heading {
                if out.is_some() {
                    break;
                }
                if h.trim().eq_ignore_ascii_case(title) {
                    out = Some((n + 1, Vec::new()));
                }
                continue;
            }
            if let Some((_, body)) = out.as_mut() {
                body.push((n + 1, line));
            }
        }
        out
    }

    /// Data rows of the first Markdown table in a section with their lines:
    /// cells trimmed, header and rule removed.
    fn table_rows(&self, title: &str) -> Option<Vec<(usize, Vec<String>)>> {
        let (_, body) = self.section_lines(title)?;
        let rows: Vec<(usize, Vec<String>)> = body
            .into_iter()
            .map(|(n, l)| (n, l.trim()))
            .skip_while(|(_, l)| !l.starts_with('|'))
            .take_while(|(_, l)| l.starts_with('|'))
            .map(|(n, l)| (n, l.trim_matches('|').split('|').map(|c| c.trim().to_owned()).collect()))
            .collect();
        let is_rule =
            |r: &Vec<String>| r.iter().all(|c| !c.is_empty() && c.chars().all(|ch| matches!(ch, '-' | ':' | ' ')));
        Some(rows.into_iter().skip(1).filter(|(_, r)| !is_rule(r)).collect())
    }
}

impl Tailoring {
    fn new(line: usize, cells: Vec<String>) -> Tailoring {
        let mut cells = cells.into_iter();
        Tailoring {
            line,
            process: cells.next().unwrap_or_default(),
            how: cells.next().unwrap_or_default(),
            reason: cells.next().unwrap_or_default(),
        }
    }
}

impl Stage {
    fn new(line: usize, cells: Vec<String>) -> Stage {
        let mut cells = cells.into_iter();
        Stage {
            line,
            name: cells.next().unwrap_or_default(),
            gate: cells.next().unwrap_or_default(),
            status: cells.next().unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_table_rows() {
        let s = Plan::parse(
            "# SEMP\n\n## Environments\n\nText.\n\n| Name | Description |\n|---|---|\n| ref | CI box |\n| dev | laptop |\n\n## Other\n| a |\n",
        );
        assert_eq!(s.table("environments").unwrap(), vec![vec!["ref", "CI box"], vec!["dev", "laptop"]]);
        assert!(s.table("missing").is_none());
    }

    #[test]
    fn reads_tailoring_rows() {
        let s = Plan::parse(
            "# SEMP\n\n## Tailoring\n\n| Process | How | Reason |\n|---|---|---|\n| Reviews | N/A | One-person project |\n| Verification | gate |\n\n## Other\n",
        );
        let rows = s.tailoring().unwrap();
        assert_eq!(
            rows[0],
            Tailoring { line: 7, process: "Reviews".into(), how: "N/A".into(), reason: "One-person project".into() }
        );
        assert_eq!((rows[1].line, rows[1].how.as_str(), rows[1].reason.as_str()), (8, "gate", ""));
        assert_eq!(s.section_line("tailoring"), Some(3));
        assert!(Plan::parse("# SEMP\n\n## Other\n").tailoring().is_none());
        assert!(Plan::parse("## Tailoring\n\nNo table here.\n").tailoring().is_some_and(|r| r.is_empty()));
    }

    #[test]
    fn processes_come_from_the_table() {
        let s = Plan::parse(
            "## Tailoring\n\n| Process | How | Reason |\n|---|---|---|\n| Reviews | gate |\n|  | blank |\n",
        );
        assert_eq!(processes(&s), vec!["Reviews".to_owned()]);
        assert!(processes(&Plan::parse("# SEMP\n")).is_empty(), "a plan with no table names no process");
    }

    #[test]
    fn reads_lifecycle_rows() {
        let s = Plan::parse(
            "## Lifecycle\n\n| Stage | Gate | Status |\n|---|---|---|\n| Problem definition | StRR | current |\n| Integration | IRR |  |\n\n## Other\n",
        );
        let rows = s.lifecycle().unwrap();
        assert_eq!(
            rows[0],
            Stage { line: 5, name: "Problem definition".into(), gate: "StRR".into(), status: "current".into() }
        );
        assert_eq!((rows[1].line, rows[1].name.as_str(), rows[1].status.as_str()), (6, "Integration", ""));
        assert_eq!(
            Plan::parse("## Stages\n\n| Stage | Gate | Status |\n|---|---|---|\n| Validation | FCA | passed |\n")
                .lifecycle()
                .unwrap()[0]
                .name,
            "Validation"
        );
        assert!(Plan::parse("# SEMP\n").lifecycle().is_none());
    }

    #[test]
    fn stages_are_recognised_in_order() {
        assert_eq!(lifecycle_stage("problem definition"), Some(0));
        assert_eq!(lifecycle_stage(" Validation "), Some(5));
        assert_eq!(lifecycle_stage("Fabrication"), None);
    }
}
