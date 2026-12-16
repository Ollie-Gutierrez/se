//! Deterministic lookup into a local reference corpus (`se ref`).
//!
//! A corpus is a directory holding `sectionmap.toml`, a text file whose pages
//! are separated by form feeds, and optionally a process-map file. The corpus
//! is supplied by the user; `se` ships no corpus content.

use regex::Regex;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

pub const MAP_FILE: &str = "sectionmap.toml";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SectionMap {
    text: String,
    processes: Option<String>,
    process_start: Option<String>,
    #[serde(default)]
    process_ids: BTreeMap<String, String>,
    #[serde(default)]
    topic: Vec<Topic>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Topic {
    pub key: String,
    pub from: usize,
    pub to: Option<usize>,
    pub content: String,
    #[serde(default)]
    pub process: Vec<String>,
}

#[derive(Debug)]
pub enum Error {
    Io(PathBuf, std::io::Error),
    Map(String),
    UnknownTopic {
        query: String,
        suggestions: Vec<String>,
    },
    PageRange {
        key: String,
        from: usize,
        to: usize,
        pages: usize,
    },
    ProcessMissing {
        key: String,
        id: String,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(p, e) => write!(f, "{}: {e}", p.display()),
            Error::Map(m) => write!(f, "{MAP_FILE}: {m}"),
            Error::UnknownTopic { query, suggestions } if suggestions.is_empty() => {
                write!(f, "unknown topic '{query}'; run `se ref` to list topics")
            }
            Error::UnknownTopic { query, suggestions } => {
                write!(
                    f,
                    "unknown topic '{query}'; did you mean: {}",
                    suggestions.join(", ")
                )
            }
            Error::PageRange {
                key,
                from,
                to,
                pages,
            } => write!(
                f,
                "topic '{key}' covers p.{from} to p.{to} but the corpus text has {pages} pages; fix {MAP_FILE}"
            ),
            Error::ProcessMissing { key, id } => write!(
                f,
                "process '{key}' maps to '{id}', which has no block in the process file; fix [process_ids] in {MAP_FILE}"
            ),
        }
    }
}

impl std::error::Error for Error {}

pub struct Corpus {
    topics: Vec<Topic>,
    process_ids: BTreeMap<String, String>,
    pages: Vec<String>,
    blocks: BTreeMap<String, String>,
}

#[derive(Debug)]
pub enum Ref {
    Topic {
        topic: Topic,
        from: usize,
        to: usize,
        text: String,
    },
    Process {
        key: String,
        text: String,
    },
}

impl Corpus {
    pub fn load(dir: &Path) -> Result<Self, Error> {
        let read = |name: &str| {
            let p = dir.join(name);
            std::fs::read_to_string(&p).map_err(|e| Error::Io(p, e))
        };
        let map_src = read(MAP_FILE)?;
        let map: SectionMap = toml::from_str(&map_src).map_err(|e| Error::Map(e.to_string()))?;
        let text = read(&map.text)?;
        let processes = map.processes.as_deref().map(read).transpose()?;
        Self::build(map, &text, processes.as_deref())
    }

    pub fn from_parts(map_toml: &str, text: &str, processes: Option<&str>) -> Result<Self, Error> {
        let map: SectionMap = toml::from_str(map_toml).map_err(|e| Error::Map(e.to_string()))?;
        Self::build(map, text, processes)
    }

    fn build(map: SectionMap, text: &str, processes: Option<&str>) -> Result<Self, Error> {
        let mut pages: Vec<String> = text.split('\x0c').map(str::to_owned).collect();
        // pdftotext ends the last page with a form feed, leaving an empty tail.
        if pages.last().is_some_and(|p| p.trim().is_empty()) {
            pages.pop();
        }
        let mut blocks = BTreeMap::new();
        if let (Some(src), Some(pat)) = (processes, map.process_start.as_deref()) {
            let re = Regex::new(pat).map_err(|e| Error::Map(format!("process_start: {e}")))?;
            let starts: Vec<(usize, String)> = re
                .captures_iter(src)
                .filter_map(|c| Some((c.get(0)?.start(), c.get(1)?.as_str().to_owned())))
                .collect();
            for (i, (start, id)) in starts.iter().enumerate() {
                let end = starts.get(i + 1).map_or(src.len(), |n| n.0);
                blocks
                    .entry(id.clone())
                    .or_insert_with(|| src[*start..end].trim_end().to_owned());
            }
        }
        Ok(Corpus {
            topics: map.topic,
            process_ids: map.process_ids,
            pages,
            blocks,
        })
    }

    pub fn topics(&self) -> &[Topic] {
        &self.topics
    }

    pub fn process_keys(&self) -> impl Iterator<Item = &str> {
        self.process_ids.keys().map(String::as_str)
    }

    pub fn lookup(&self, query: &str) -> Result<Ref, Error> {
        let q = query.to_ascii_lowercase();
        if let Some(t) = self.topics.iter().find(|t| t.key == q) {
            let to = t.to.unwrap_or(self.pages.len());
            if t.from == 0 || t.from > to || to > self.pages.len() {
                return Err(Error::PageRange {
                    key: t.key.clone(),
                    from: t.from,
                    to,
                    pages: self.pages.len(),
                });
            }
            let text = (t.from..=to)
                .map(|n| format!("[p.{n}]\n{}", self.pages[n - 1].trim_end()))
                .collect::<Vec<_>>()
                .join("\n");
            return Ok(Ref::Topic {
                topic: t.clone(),
                from: t.from,
                to,
                text,
            });
        }
        if let Some(id) = self.process_ids.get(&q) {
            let text = self.blocks.get(id).ok_or_else(|| Error::ProcessMissing {
                key: q.clone(),
                id: id.clone(),
            })?;
            return Ok(Ref::Process {
                key: q,
                text: text.clone(),
            });
        }
        let suggestions = self
            .topics
            .iter()
            .map(|t| t.key.as_str())
            .chain(self.process_keys())
            .filter(|k| k.contains(&q) || q.contains(*k))
            .map(str::to_owned)
            .collect();
        Err(Error::UnknownTopic {
            query: query.to_owned(),
            suggestions,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAP: &str = r#"
text = "t.txt"
processes = "p.txt"
process_start = '(?m)^(P\d+) - .*\nSummary'

[process_ids]
requirements-analysis = "P1"
ghost = "P9"

[[topic]]
key = "intro"
from = 1
to = 2
content = "Intro"

[[topic]]
key = "tail"
from = 3
content = "To the end"

[[topic]]
key = "broken"
from = 2
to = 9
content = "Past the end"
"#;
    const TEXT: &str = "page one\x0cpage two\x0cpage three\x0c";
    const PROC: &str =
        "head\nP1 - Analyse\nSummary\nstep 1\nsee P2 - not a block\nP2 - Other\nSummary\nstep x\n";

    fn corpus() -> Corpus {
        Corpus::from_parts(MAP, TEXT, Some(PROC)).unwrap()
    }

    #[test]
    fn topic_returns_marked_page_range() {
        let Ref::Topic { text, from, to, .. } = corpus().lookup("INTRO").unwrap() else {
            panic!()
        };
        assert_eq!((from, to), (1, 2));
        assert_eq!(text, "[p.1]\npage one\n[p.2]\npage two");
    }

    #[test]
    fn open_ended_topic_runs_to_last_page() {
        let Ref::Topic { to, .. } = corpus().lookup("tail").unwrap() else {
            panic!()
        };
        assert_eq!(to, 3);
    }

    #[test]
    fn process_key_returns_its_block_only() {
        let Ref::Process { text, .. } = corpus().lookup("requirements-analysis").unwrap() else {
            panic!()
        };
        assert_eq!(text, "P1 - Analyse\nSummary\nstep 1\nsee P2 - not a block");
    }

    #[test]
    fn errors_name_the_fix() {
        let c = corpus();
        assert!(matches!(c.lookup("broken"), Err(Error::PageRange { .. })));
        assert!(matches!(
            c.lookup("ghost"),
            Err(Error::ProcessMissing { .. })
        ));
        let Err(Error::UnknownTopic { suggestions, .. }) = c.lookup("requirements") else {
            panic!()
        };
        assert_eq!(suggestions, vec!["requirements-analysis"]);
    }
}
