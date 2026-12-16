//! Minimal SEMP reading: level-2 sections and Markdown tables (spec 8.3).
//! Full SEMP parsing arrives in M6; this covers what evidence needs.

use std::path::Path;

pub const SEMP_FILE: &str = "se/semp.md";

pub struct Semp {
    src: String,
}

impl Semp {
    /// Missing SEMP reads as empty, so defaults apply.
    pub fn load(root: &Path) -> std::io::Result<Semp> {
        match std::fs::read_to_string(root.join(SEMP_FILE)) {
            Ok(src) => Ok(Semp { src }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Semp { src: String::new() }),
            Err(e) => Err(e),
        }
    }

    pub fn parse(src: &str) -> Semp {
        Semp {
            src: src.to_owned(),
        }
    }

    /// Body of `## <title>` (case-insensitive), up to the next level-1 or level-2 heading.
    pub fn section(&self, title: &str) -> Option<String> {
        let mut out: Option<Vec<&str>> = None;
        for line in self.src.lines() {
            let heading = line
                .strip_prefix("## ")
                .or_else(|| line.strip_prefix("# ").map(|_| ""));
            if let Some(h) = heading {
                if out.is_some() {
                    break;
                }
                if h.trim().eq_ignore_ascii_case(title) {
                    out = Some(Vec::new());
                }
                continue;
            }
            if let Some(o) = out.as_mut() {
                o.push(line);
            }
        }
        out.map(|o| o.join("\n"))
    }

    /// Data rows of the first Markdown table in a section, cells trimmed, header and rule removed.
    pub fn table(&self, title: &str) -> Option<Vec<Vec<String>>> {
        let body = self.section(title)?;
        let rows: Vec<Vec<String>> = body
            .lines()
            .map(str::trim)
            .skip_while(|l| !l.starts_with('|'))
            .take_while(|l| l.starts_with('|'))
            .map(|l| {
                l.trim_matches('|')
                    .split('|')
                    .map(|c| c.trim().to_owned())
                    .collect()
            })
            .collect();
        let is_rule = |r: &Vec<String>| {
            r.iter()
                .all(|c| !c.is_empty() && c.chars().all(|ch| matches!(ch, '-' | ':' | ' ')))
        };
        Some(rows.into_iter().skip(1).filter(|r| !is_rule(r)).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_table_rows() {
        let s = Semp::parse(
            "# SEMP\n\n## Environments\n\nText.\n\n| Name | Description |\n|---|---|\n| ref | CI box |\n| dev | laptop |\n\n## Other\n| a |\n",
        );
        assert_eq!(
            s.table("environments").unwrap(),
            vec![vec!["ref", "CI box"], vec!["dev", "laptop"]]
        );
        assert!(s.table("missing").is_none());
    }
}
