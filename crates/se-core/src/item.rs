//! Item files: parsing and canonical rendering (spec 8.1).
//!
//! An item is a level-2 heading starting with an ID, then `key: value`
//! attribute lines, a blank line, then free text. Anything else in a file is
//! kept verbatim as a raw segment. Fenced code blocks are never parsed.

use regex::Regex;
use std::fmt;
use std::path::PathBuf;
use std::sync::LazyLock;

static HEADING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^## ([A-Z][A-Z0-9]*)-(\d+)(?:\s+(.*?))?\s*$").unwrap());
static ATTR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([a-z][a-z0-9-]*):\s*(.*?)\s*$").unwrap());
static ID_IN_TEXT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b([A-Z][A-Z0-9]*)-(\d+)\b").unwrap());

/// Attributes whose values are comma-separated lists.
pub const LIST_KEYS: &[&str] = &[
    "from", "see", "after", "verify", "owns", "actors", "in", "out", "between", "source", "alloc",
    "process",
];

#[derive(Debug, Clone, Eq)]
pub struct Id {
    pub prefix: String,
    pub num: u32,
    pub raw: String,
}

impl PartialEq for Id {
    fn eq(&self, o: &Self) -> bool {
        self.prefix == o.prefix && self.num == o.num
    }
}
impl std::hash::Hash for Id {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.prefix.hash(h);
        self.num.hash(h);
    }
}
impl Ord for Id {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        (&self.prefix, self.num).cmp(&(&o.prefix, o.num))
    }
}
impl PartialOrd for Id {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.raw)
    }
}

impl Id {
    pub fn new(prefix: &str, num: u32) -> Id {
        Id {
            prefix: prefix.to_owned(),
            num,
            raw: format!("{prefix}-{num:03}"),
        }
    }

    /// Parses a whole string as one ID, e.g. `SYR-012`.
    pub fn parse(s: &str) -> Option<Id> {
        let c = ID_IN_TEXT.captures(s.trim())?;
        if c.get(0)?.as_str() != s.trim() {
            return None;
        }
        Some(Id {
            prefix: c[1].to_owned(),
            num: c[2].parse().ok()?,
            raw: c[0].to_owned(),
        })
    }

    /// Every ID-shaped token in free text.
    pub fn find_all(s: &str) -> Vec<Id> {
        ID_IN_TEXT
            .captures_iter(s)
            .filter_map(|c| {
                Some(Id {
                    prefix: c[1].to_owned(),
                    num: c[2].parse().ok()?,
                    raw: c[0].to_owned(),
                })
            })
            .collect()
    }

    /// Regex matching this ID in code and test names: `-` or `_`, any zero padding.
    pub fn code_pattern(&self) -> Regex {
        // Not \b: `_` is a word character, and test names use `test_SYR_012_x`.
        Regex::new(&format!(
            r"(?:^|[^A-Za-z0-9]){}[-_]0*{}(?:[^0-9]|$)",
            regex::escape(&self.prefix),
            self.num
        ))
        .unwrap()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Attr {
    pub key: String,
    pub value: String,
    pub line: usize,
}

#[derive(Debug, Clone)]
pub struct Item {
    pub id: Id,
    pub title: String,
    pub attrs: Vec<Attr>,
    pub body: String,
    pub file: PathBuf,
    pub line: usize,
}

impl Item {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|a| a.key == key)
            .map(|a| a.value.as_str())
    }

    pub fn attr(&self, key: &str) -> Option<&Attr> {
        self.attrs.iter().find(|a| a.key == key)
    }

    pub fn list(&self, key: &str) -> Vec<&str> {
        self.get(key).map(split_list).unwrap_or_default()
    }

    /// IDs named by a list attribute; non-ID entries are ignored.
    pub fn ids(&self, key: &str) -> Vec<Id> {
        self.list(key).into_iter().filter_map(Id::parse).collect()
    }

    pub fn set(&mut self, key: &str, value: &str) {
        match self.attrs.iter_mut().find(|a| a.key == key) {
            Some(a) => a.value = value.to_owned(),
            None => self.attrs.push(Attr {
                key: key.to_owned(),
                value: value.to_owned(),
                line: 0,
            }),
        }
    }

    pub fn unset(&mut self, key: &str) {
        self.attrs.retain(|a| a.key != key);
    }

    pub fn is_retired(&self) -> bool {
        self.get("retired").is_some()
    }
}

pub fn split_list(v: &str) -> Vec<&str> {
    v.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect()
}

#[derive(Debug, Clone)]
pub enum Segment {
    Raw(String),
    Item(Item),
}

#[derive(Debug, Clone)]
pub struct File {
    pub path: PathBuf,
    pub segments: Vec<Segment>,
}

/// A problem found while parsing, reported by `se check`.
#[derive(Debug, Clone, PartialEq)]
pub struct ParseIssue {
    pub line: usize,
    pub message: String,
}

impl File {
    pub fn items(&self) -> impl Iterator<Item = &Item> {
        self.segments.iter().filter_map(|s| match s {
            Segment::Item(i) => Some(i),
            Segment::Raw(_) => None,
        })
    }

    pub fn items_mut(&mut self) -> impl Iterator<Item = &mut Item> {
        self.segments.iter_mut().filter_map(|s| match s {
            Segment::Item(i) => Some(i),
            Segment::Raw(_) => None,
        })
    }

    pub fn parse(path: PathBuf, src: &str) -> (File, Vec<ParseIssue>) {
        let mut segments = Vec::new();
        let mut issues = Vec::new();
        let mut raw: Vec<&str> = Vec::new();
        let mut cur: Option<(Item, Vec<&str>, bool)> = None; // item, body lines, still in attrs
        let mut fence: Option<&str> = None;

        let flush_item = |cur: &mut Option<(Item, Vec<&str>, bool)>,
                          segments: &mut Vec<Segment>| {
            if let Some((mut item, body, _)) = cur.take() {
                item.body = body.join("\n").trim().to_owned();
                segments.push(Segment::Item(item));
            }
        };

        for (n, line) in src.lines().enumerate() {
            let ln = n + 1;
            let marker = line.trim_start();
            let fence_tok = ["```", "~~~"].into_iter().find(|t| marker.starts_with(t));
            if let Some(open) = fence {
                if fence_tok == Some(open) {
                    fence = None;
                }
                push_line(&mut cur, &mut raw, line);
                continue;
            }
            if let Some(t) = fence_tok {
                fence = Some(t);
                if let Some((_, _, in_attrs)) = cur.as_mut() {
                    *in_attrs = false;
                }
                push_line(&mut cur, &mut raw, line);
                continue;
            }
            if let Some(c) = HEADING.captures(line) {
                flush_item(&mut cur, &mut segments);
                flush_raw(&mut raw, &mut segments);
                let id = Id {
                    prefix: c[1].to_owned(),
                    num: c[2].parse().unwrap_or(u32::MAX),
                    raw: format!("{}-{}", &c[1], &c[2]),
                };
                let item = Item {
                    id,
                    title: c.get(3).map_or("", |m| m.as_str()).to_owned(),
                    attrs: Vec::new(),
                    body: String::new(),
                    file: path.clone(),
                    line: ln,
                };
                cur = Some((item, Vec::new(), true));
                continue;
            }
            if line.starts_with("# ") || line.starts_with("## ") {
                flush_item(&mut cur, &mut segments);
                raw.push(line);
                continue;
            }
            if let Some((item, _, in_attrs @ true)) = cur.as_mut() {
                if let Some(c) = ATTR.captures(line) {
                    let key = c[1].to_owned();
                    if item.attrs.iter().any(|a| a.key == key) {
                        issues.push(ParseIssue {
                            line: ln,
                            message: format!(
                                "{}: duplicate attribute '{key}'; merge into one line",
                                item.id
                            ),
                        });
                    } else {
                        item.attrs.push(Attr {
                            key,
                            value: c.get(2).map_or("", |m| m.as_str()).to_owned(),
                            line: ln,
                        });
                    }
                    continue;
                }
                *in_attrs = false;
            }
            push_line(&mut cur, &mut raw, line);
        }
        flush_item(&mut cur, &mut segments);
        flush_raw(&mut raw, &mut segments);
        (File { path, segments }, issues)
    }

    /// Canonical form (spec 8.1, `se fmt`).
    pub fn render(&self) -> String {
        let parts: Vec<String> = self
            .segments
            .iter()
            .map(|s| match s {
                Segment::Raw(r) => r.trim_end().to_owned(),
                Segment::Item(i) => render_item(i),
            })
            .filter(|s| !s.is_empty())
            .collect();
        if parts.is_empty() {
            String::new()
        } else {
            parts.join("\n\n") + "\n"
        }
    }
}

fn push_line<'a>(
    cur: &mut Option<(Item, Vec<&'a str>, bool)>,
    raw: &mut Vec<&'a str>,
    line: &'a str,
) {
    match cur {
        Some((_, body, _)) => body.push(line),
        None => raw.push(line),
    }
}

fn flush_raw(raw: &mut Vec<&str>, segments: &mut Vec<Segment>) {
    let text = raw.join("\n");
    raw.clear();
    let text = text.trim_matches('\n');
    if !text.trim().is_empty() {
        segments.push(Segment::Raw(text.to_owned()));
    }
}

pub fn render_item(i: &Item) -> String {
    let mut out = format!("## {}", i.id.raw);
    if !i.title.trim().is_empty() {
        out.push(' ');
        out.push_str(i.title.trim());
    }
    for a in &i.attrs {
        let v = if LIST_KEYS.contains(&a.key.as_str()) {
            split_list(&a.value).join(", ")
        } else {
            a.value.split_whitespace().collect::<Vec<_>>().join(" ")
        };
        out.push_str(&format!("\n{}: {v}", a.key));
    }
    let body: Vec<&str> = i.body.trim().lines().map(str::trim_end).collect();
    if !body.is_empty() {
        out.push_str("\n\n");
        out.push_str(&body.join("\n"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(src: &str) -> File {
        let (f, issues) = File::parse("x.md".into(), src);
        assert!(issues.is_empty(), "{issues:?}");
        f
    }

    #[test]
    fn parses_item_attrs_and_body() {
        let f = parse(
            "# Requirements\n\n## SYR-012 Export time\nfrom: STR-004,FN-007\nverify: T\n\nWhen asked, it shall export.\n",
        );
        let i = f.items().next().unwrap();
        assert_eq!(i.id, Id::new("SYR", 12));
        assert_eq!(i.title, "Export time");
        assert_eq!(i.ids("from"), vec![Id::new("STR", 4), Id::new("FN", 7)]);
        assert_eq!(i.body, "When asked, it shall export.");
        assert_eq!(i.attr("verify").unwrap().line, 5);
    }

    #[test]
    fn fenced_blocks_are_not_items() {
        let f = parse("```\n## SYR-001 Example\nfrom: X\n```\n");
        assert_eq!(f.items().count(), 0);
    }

    #[test]
    fn fence_inside_item_stays_in_body() {
        let f = parse("## SYR-001 A\nverify: T\n\n```\n## SYR-002 B\n```\n");
        assert_eq!(f.items().count(), 1);
        assert!(f.items().next().unwrap().body.contains("SYR-002"));
    }

    #[test]
    fn non_id_heading_ends_item() {
        let f = parse("## SYR-001 A\n\nbody\n\n## Notes\nfree text\n");
        assert_eq!(f.items().next().unwrap().body, "body");
        assert_eq!(f.render(), "## SYR-001 A\n\nbody\n\n## Notes\nfree text\n");
    }

    #[test]
    fn render_is_canonical_and_idempotent() {
        let src = "# T\n\n\n## SYR-1   Title  \nfrom:STR-1 ,  STR-2\nclass:   performance\nStatement with no blank line.   \n\n\n## SYR-2\n";
        let (f, _) = File::parse("x.md".into(), src);
        let out = f.render();
        assert_eq!(
            out,
            "# T\n\n## SYR-1 Title\nfrom: STR-1, STR-2\nclass: performance\n\nStatement with no blank line.\n\n## SYR-2\n"
        );
        assert_eq!(File::parse("x.md".into(), &out).0.render(), out);
    }

    #[test]
    fn duplicate_attr_is_reported() {
        let (_, issues) = File::parse("x.md".into(), "## SYR-1 A\nverify: T\nverify: I\n");
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].line, 3);
    }

    #[test]
    fn code_pattern_matches_test_names() {
        let p = Id::new("SYR", 12).code_pattern();
        assert!(p.is_match("fn test_SYR_012_export()"));
        assert!(p.is_match("it(\"SYR-12 export\")"));
        assert!(!p.is_match("SYR-0120"));
        assert!(!p.is_match("XSYR-012"));
    }
}
