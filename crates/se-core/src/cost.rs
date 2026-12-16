//! Cost and time log (spec 5.2 rule 9): one JSON line per session or human activity.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

pub const COST_FILE: &str = "se/costs.jsonl";

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    /// Unix seconds.
    pub ts: u64,
    /// Agent role, or `owner` for human time.
    pub role: String,
    pub stage: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub harness: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default)]
    pub input_tokens: u64,
    #[serde(default)]
    pub output_tokens: u64,
    #[serde(default)]
    pub cached_tokens: u64,
    #[serde(default)]
    pub usd: f64,
    #[serde(default)]
    pub seconds: u64,
}

#[derive(Debug, Default, Serialize, PartialEq)]
pub struct Totals {
    pub sessions: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cached_tokens: u64,
    pub usd: f64,
    pub seconds: u64,
}

impl Totals {
    fn add(&mut self, e: &Entry) {
        self.sessions += 1;
        self.input_tokens += e.input_tokens;
        self.output_tokens += e.output_tokens;
        self.cached_tokens += e.cached_tokens;
        self.usd += e.usd;
        self.seconds += e.seconds;
    }
}

pub fn append(root: &Path, e: &Entry) -> std::io::Result<()> {
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(root.join(COST_FILE))?;
    writeln!(f, "{}", serde_json::to_string(e).expect("entry serialises"))
}

/// Entries in the log; malformed lines are reported by line number.
pub fn read(root: &Path) -> std::io::Result<(Vec<Entry>, Vec<usize>)> {
    let src = match std::fs::read_to_string(root.join(COST_FILE)) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok((vec![], vec![])),
        Err(e) => return Err(e),
    };
    let (mut ok, mut bad) = (Vec::new(), Vec::new());
    for (n, line) in src
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
    {
        match serde_json::from_str(line) {
            Ok(e) => ok.push(e),
            Err(_) => bad.push(n + 1),
        }
    }
    Ok((ok, bad))
}

pub fn by_role(entries: &[Entry]) -> BTreeMap<String, Totals> {
    let mut m: BTreeMap<String, Totals> = BTreeMap::new();
    for e in entries {
        m.entry(e.role.clone()).or_default().add(e);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_totals() {
        let dir = std::env::temp_dir().join(format!("se-cost-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("se")).unwrap();
        let e = Entry {
            ts: 1,
            role: "implementer".into(),
            stage: "build".into(),
            input_tokens: 100,
            usd: 0.5,
            ..Default::default()
        };
        append(&dir, &e).unwrap();
        append(&dir, &e).unwrap();
        std::fs::write(
            dir.join(COST_FILE),
            std::fs::read_to_string(dir.join(COST_FILE)).unwrap() + "not json\n",
        )
        .unwrap();
        let (entries, bad) = read(&dir).unwrap();
        assert_eq!(entries, vec![e.clone(), e]);
        assert_eq!(bad, vec![3]);
        let t = &by_role(&entries)["implementer"];
        assert_eq!((t.sessions, t.input_tokens, t.usd), (2, 200, 1.0));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
