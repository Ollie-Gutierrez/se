//! Evidence records and adapters (spec 7.7).
//!
//! Every piece of verification evidence becomes a canonical [`Record`]. Adapters
//! turn external output (JUnit XML, canonical JSON, or anything a project-declared
//! command can read) into records. The fingerprint of a record always comes from
//! the stamp `se gate` wrote beside the results, never from the record itself,
//! so test code cannot claim freshness.

use crate::glob;
use crate::item::Id;
use crate::plan::Plan;
use crate::predicate;
use crate::schema;
use quick_xml::events::Event;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;

pub const RESULTS_DIR: &str = "se/.results";
pub const STAMP_FILE: &str = "FINGERPRINT";
pub const SIGNED_FILE: &str = "se/evidence/signed.jsonl";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Verdict,
    Measurement,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Pass,
    Fail,
    Skip,
}

fn one() -> u32 {
    1
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    #[serde(default = "one")]
    pub schema: u32,
    pub item: String,
    pub method: String,
    pub kind: Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<Verdict>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metric: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub samples: Vec<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signed: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ts: Option<u64>,
    /// Failure text of a failed JUnit test: message attribute and body, truncated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<String>,
}

const FAILURE_TEXT_MAX: usize = 4096;

/// Default setup-error patterns (case-insensitive regexes).
const SETUP_PATTERNS: &[&str] = &[
    r"called .(Result|Option)::unwrap\(\)",
    r"called .(Result|Option)::expect\(\)",
    r"No such file or directory",
    r"Permission denied",
    r"failed to (spawn|execute)",
    r"(expected value|EOF while parsing|invalid type).*line \d+ column \d+",
    r"TOML parse error",
];

/// The first line of a failure text that matches a setup-error pattern, the
/// defaults or one of `extra`.
pub fn setup_error(text: &str, extra: &[String]) -> Option<String> {
    let res: Vec<regex::Regex> = SETUP_PATTERNS
        .iter()
        .map(|s| s.to_string())
        .chain(extra.iter().cloned())
        .filter_map(|p| regex::RegexBuilder::new(&p).case_insensitive(true).build().ok())
        .collect();
    text.lines().map(str::trim).find(|l| res.iter().any(|r| r.is_match(l))).map(str::to_owned)
}

impl Record {
    pub fn verdict(item: &str, method: &str, result: Verdict) -> Record {
        Record {
            schema: 1,
            item: item.to_owned(),
            method: method.to_owned(),
            kind: Kind::Verdict,
            result: Some(result),
            metric: None,
            value: None,
            samples: vec![],
            unit: None,
            env: None,
            fingerprint: None,
            source: None,
            signed: None,
            notes: None,
            ts: None,
            failure: None,
        }
    }

    pub fn id(&self) -> Option<Id> {
        Id::parse(&self.item)
    }

    /// Samples in recorded order; `value` counts as one sample.
    pub fn all_samples(&self) -> Vec<f64> {
        self.value.into_iter().chain(self.samples.iter().copied()).collect()
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.schema != 1 {
            return Err(format!("schema {} is not supported; use 1", self.schema));
        }
        if self.id().is_none() {
            return Err(format!("item '{}' is not an item ID", self.item));
        }
        if !["I", "D", "A", "T", "S"].contains(&self.method.as_str()) {
            return Err(format!("method '{}' must be one of I, D, A, T, S", self.method));
        }
        match self.kind {
            Kind::Verdict if self.result.is_none() => Err("a verdict needs `result`".into()),
            Kind::Measurement if self.metric.is_none() => Err("a measurement needs `metric`".into()),
            Kind::Measurement if self.all_samples().is_empty() => {
                Err("a measurement needs `value` or `samples`".into())
            }
            Kind::Measurement if !predicate::known_unit(self.unit.as_deref().unwrap_or("")) => {
                Err(format!("unknown unit '{}'", self.unit.as_deref().unwrap_or("")))
            }
            _ => Ok(()),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Adapter {
    Junit,
    Json,
    Command(Vec<String>),
}

#[derive(Debug, Clone)]
pub struct AdapterDef {
    pub name: String,
    pub input: String,
    pub adapter: Adapter,
    pub fixture: Option<PathBuf>,
}

/// Adapters from the SEMP `## Evidence adapters` table, or the built-in defaults.
pub fn adapters(plan: &Plan) -> Result<Vec<AdapterDef>, String> {
    let Some(rows) = plan.table("Evidence adapters") else {
        return Ok(vec![
            AdapterDef {
                name: "junit".into(),
                input: format!("{RESULTS_DIR}/**/*.xml"),
                adapter: Adapter::Junit,
                fixture: None,
            },
            AdapterDef {
                name: "json".into(),
                input: format!("{RESULTS_DIR}/**/*.jsonl"),
                adapter: Adapter::Json,
                fixture: None,
            },
        ]);
    };
    rows.into_iter()
        .map(|r| {
            let cell = |i: usize| r.get(i).map(|s| s.trim_matches('`').trim().to_owned()).unwrap_or_default();
            let (name, input, cmd, fixture) = (cell(0), cell(1), cell(2), cell(3));
            if name.is_empty() || input.is_empty() || cmd.is_empty() {
                return Err(format!("Evidence adapters row '{}' needs Name, Input and Command", r.join(" | ")));
            }
            let adapter = match cmd.as_str() {
                "builtin:junit" => Adapter::Junit,
                "builtin:json" => Adapter::Json,
                c if c.starts_with("builtin:") => {
                    return Err(format!("unknown built-in adapter '{c}'; use builtin:junit or builtin:json"));
                }
                c => Adapter::Command(c.split_whitespace().map(str::to_owned).collect()),
            };
            let fixture = (!fixture.is_empty() && fixture != "-").then(|| PathBuf::from(fixture));
            Ok(AdapterDef { name, input, adapter, fixture })
        })
        .collect()
}

pub fn run_adapter(root: &Path, a: &Adapter, file: &Path) -> Result<Vec<Record>, String> {
    run_at(root, a, &root.join(file), &file.display().to_string())
}

fn run_at(root: &Path, a: &Adapter, full: &Path, label: &str) -> Result<Vec<Record>, String> {
    match a {
        Adapter::Junit => {
            let src = std::fs::read_to_string(full).map_err(|e| e.to_string())?;
            junit(&src, label)
        }
        Adapter::Json => {
            let src = std::fs::read_to_string(full).map_err(|e| e.to_string())?;
            json_lines(&src)
        }
        Adapter::Command(argv) => {
            let (prog, args) = argv.split_first().ok_or("empty adapter command")?;
            let prog_path = if prog.contains('/') { root.join(prog).display().to_string() } else { prog.clone() };
            let out = Command::new(&prog_path)
                .args(args)
                .arg(full)
                .current_dir(root)
                .output()
                .map_err(|e| format!("cannot run adapter '{prog}': {e}"))?;
            if !out.status.success() {
                return Err(format!(
                    "adapter '{prog}' exited {}: {}",
                    out.status,
                    String::from_utf8_lossy(&out.stderr).trim()
                ));
            }
            json_lines(&String::from_utf8_lossy(&out.stdout))
        }
    }
}

fn json_lines(src: &str) -> Result<Vec<Record>, String> {
    src.lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(n, l)| {
            let r: Record = serde_json::from_str(l).map_err(|e| format!("line {}: {e}", n + 1))?;
            r.validate().map_err(|e| format!("line {}: {e}", n + 1))?;
            Ok(r)
        })
        .collect()
}

static TEST_ID: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"(?:^|[^A-Za-z0-9])([A-Z][A-Z0-9]*)[-_](\d+)").unwrap());

/// IDs of declared item types named in a test name; `_` and `-` both match.
pub fn ids_in_test_name(s: &str) -> Vec<String> {
    let mut v: Vec<String> = TEST_ID
        .captures_iter(s)
        .filter(|c| schema::kind(&c[1]).is_some())
        .filter_map(|c| Some(Id::new(&c[1], c[2].parse().ok()?).raw))
        .collect();
    v.sort();
    v.dedup();
    v
}

/// JUnit XML: one verdict (method T) per test case per item ID in its name.
pub fn junit(src: &str, file: &str) -> Result<Vec<Record>, String> {
    let mut reader = quick_xml::Reader::from_str(src);
    let mut out = Vec::new();
    let mut current: Option<(String, Verdict)> = None;
    let attrs = |e: &quick_xml::events::BytesStart| -> (String, String) {
        let mut name = String::new();
        let mut class = String::new();
        for a in e.attributes().flatten() {
            let v = a.normalized_value(quick_xml::XmlVersion::Implicit1_0).map(|c| c.into_owned()).unwrap_or_default();
            match a.key.as_ref() {
                "name" => name = v,
                "classname" => class = v,
                _ => {}
            }
        }
        (name, if class.is_empty() { String::new() } else { format!("{class}.") })
    };
    let finish = |name: String, verdict: Verdict, text: &str, out: &mut Vec<Record>| {
        // a test name counts for at most one ID
        let ids = ids_in_test_name(&name);
        for id in ids.iter().filter(|_| ids.len() == 1) {
            let mut r = Record::verdict(id, "T", verdict);
            r.source = Some(format!("{file}: {name}"));
            let t = text.trim();
            if verdict == Verdict::Fail && !t.is_empty() {
                r.failure = Some(t.chars().take(FAILURE_TEXT_MAX).collect());
            }
            out.push(r);
        }
    };
    let message = |e: &quick_xml::events::BytesStart| -> String {
        e.attributes()
            .flatten()
            .find(|a| a.key.as_ref() == "message")
            .and_then(|a| a.normalized_value(quick_xml::XmlVersion::Implicit1_0).ok().map(|c| c.into_owned()))
            .unwrap_or_default()
    };
    let mut text = String::new();
    let mut in_fail = false;
    loop {
        let ev = reader.read_event().map_err(|e| format!("{file}: invalid XML: {e}"))?;
        if let Event::Start(e) = &ev
            && current.is_some()
            && matches!(e.name().as_ref(), "failure" | "error")
        {
            in_fail = true;
        }
        match ev {
            Event::Text(t) if in_fail => text.push_str(t.as_ref()),
            Event::CData(t) if in_fail => text.push_str(t.as_ref()),
            Event::GeneralRef(r) if in_fail => match r.as_ref() {
                "lt" => text.push('<'),
                "gt" => text.push('>'),
                "amp" => text.push('&'),
                "quot" => text.push('"'),
                "apos" => text.push('\''),
                _ => {}
            },
            Event::End(e) if matches!(e.name().as_ref(), "failure" | "error") => {
                in_fail = false;
                text.push('\n');
            }
            Event::Start(e) if e.name().as_ref() == "testcase" => {
                let (n, c) = attrs(&e);
                current = Some((format!("{c}{n}"), Verdict::Pass));
                text.clear();
            }
            Event::Empty(e) if e.name().as_ref() == "testcase" => {
                let (n, c) = attrs(&e);
                finish(format!("{c}{n}"), Verdict::Pass, "", &mut out);
            }
            Event::Start(e) | Event::Empty(e) if current.is_some() => {
                let v = match e.name().as_ref() {
                    "failure" | "error" => Some(Verdict::Fail),
                    "skipped" => Some(Verdict::Skip),
                    _ => None,
                };
                if v == Some(Verdict::Fail) {
                    let m = message(&e);
                    if !m.is_empty() {
                        text.push_str(&m);
                        text.push('\n');
                    }
                }
                if let (Some(v), Some(cur)) = (v, current.as_mut())
                    && cur.1 != Verdict::Fail
                {
                    cur.1 = v;
                }
            }
            Event::End(e) if e.name().as_ref() == "testcase" => {
                if let Some((n, v)) = current.take() {
                    finish(n, v, &text, &mut out);
                }
                in_fail = false;
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(out)
}

#[derive(Debug, Default)]
pub struct Collected {
    pub records: Vec<Record>,
    pub problems: Vec<String>,
}

/// File only `se gate` writes: the parsed, stamped records of one gate call.
pub const RECORDS_FILE: &str = "records.jsonl";
const GATE_MODES: &[&str] = &["fast", "test", "full"];

/// Parses the results directory `se` owns for one gate call. Only method T
/// counts from adapters; the stamp comes from `se`, never from the record.
pub fn ingest(root: &Path, plan: &Plan, dir: &Path, stamp: Option<&str>) -> Collected {
    let mut c = Collected::default();
    let defs = match adapters(plan) {
        Ok(d) => d,
        Err(e) => {
            c.problems.push(e);
            return c;
        }
    };
    let prefix = format!("{RESULTS_DIR}/");
    for d in &defs {
        let pattern = d.input.strip_prefix(&prefix).unwrap_or(&d.input);
        for file in glob::expand(dir, pattern) {
            match run_at(root, &d.adapter, &dir.join(&file), &file.display().to_string()) {
                Ok(rs) => {
                    for mut r in rs {
                        if r.method != "T" {
                            c.problems.push(format!(
                                "{} ({}): gate record for {} has method {}; only T counts from the gate",
                                file.display(),
                                d.name,
                                r.item,
                                r.method
                            ));
                            continue;
                        }
                        r.fingerprint = stamp.map(str::to_owned);
                        r.signed = None;
                        r.source.get_or_insert_with(|| file.display().to_string());
                        c.records.push(r);
                    }
                }
                Err(e) => c.problems.push(format!("{} ({}): {e}", file.display(), d.name)),
            }
        }
    }
    c
}

/// Stores the records of a gate call under `se/.results/<mode>/`.
pub fn store(root: &Path, mode: &str, records: &[Record]) -> Result<(), String> {
    let dir = root.join(RESULTS_DIR).join(mode);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut s = String::new();
    for r in records {
        s.push_str(&serde_json::to_string(r).map_err(|e| e.to_string())?);
        s.push('\n');
    }
    std::fs::write(dir.join(RECORDS_FILE), s).map_err(|e| e.to_string())
}

pub fn collect(root: &Path, _plan: &Plan) -> Collected {
    let mut c = Collected::default();
    for mode in GATE_MODES {
        let path = root.join(RESULTS_DIR).join(mode).join(RECORDS_FILE);
        match std::fs::read_to_string(&path) {
            Ok(src) => match json_lines(&src) {
                Ok(rs) => c.records.extend(rs.into_iter().filter(|r| r.method == "T" && r.signed.is_none())),
                Err(e) => c.problems.push(format!("{}: {e}", path.display())),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => c.problems.push(format!("{}: {e}", path.display())),
        }
    }
    match std::fs::read_to_string(root.join(SIGNED_FILE)) {
        Ok(src) => match json_lines(&src) {
            Ok(rs) => c.records.extend(rs.into_iter().filter(|r| r.signed.is_some())),
            Err(e) => c.problems.push(format!("{SIGNED_FILE}: {e}")),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => c.problems.push(format!("{SIGNED_FILE}: {e}")),
    }
    c
}

/// Runs each adapter's fixture: the first file in the fixture directory other
/// than `expected.jsonl` is the input; output must equal `expected.jsonl`.
pub fn check_fixtures(root: &Path, plan: &Plan) -> Vec<String> {
    let defs = match adapters(plan) {
        Ok(d) => d,
        Err(e) => return vec![e],
    };
    let mut problems = Vec::new();
    for d in defs {
        let Some(fx) = &d.fixture else {
            if matches!(d.adapter, Adapter::Command(_)) {
                problems.push(format!(
                    "adapter '{}' has no fixture; command adapters need one (input file plus expected.jsonl)",
                    d.name
                ));
            }
            continue;
        };
        let expected = match std::fs::read_to_string(root.join(fx).join("expected.jsonl"))
            .map_err(|e| e.to_string())
            .and_then(|s| json_lines(&s))
        {
            Ok(e) => e,
            Err(e) => {
                problems.push(format!("adapter '{}': {}/expected.jsonl: {e}", d.name, fx.display()));
                continue;
            }
        };
        let input = std::fs::read_dir(root.join(fx))
            .ok()
            .and_then(|rd| {
                let mut v: Vec<PathBuf> = rd
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| p.file_name().is_some_and(|n| n != "expected.jsonl"))
                    .collect();
                v.sort();
                v.into_iter().next()
            })
            .and_then(|p| p.strip_prefix(root).ok().map(Path::to_path_buf));
        let Some(input) = input else {
            problems.push(format!("adapter '{}': fixture {} has no input file", d.name, fx.display()));
            continue;
        };
        let strip = |mut r: Record| {
            r.source = None;
            r.fingerprint = None;
            r
        };
        match run_adapter(root, &d.adapter, &input) {
            Ok(got) => {
                let got: Vec<Record> = got.into_iter().map(strip).collect();
                let want: Vec<Record> = expected.into_iter().map(strip).collect();
                if got != want {
                    problems.push(format!(
                        "adapter '{}': fixture output differs from {}/expected.jsonl ({} records, expected {})",
                        d.name,
                        fx.display(),
                        got.len(),
                        want.len()
                    ));
                }
            }
            Err(e) => problems.push(format!("adapter '{}': fixture run failed: {e}", d.name)),
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<?xml version="1.0"?>
<testsuites><testsuite name="s">
  <testcase classname="export" name="test_SYR_001_time"/>
  <testcase classname="export" name="test_SYR_002_format"><failure message="x"/></testcase>
  <testcase classname="export" name="SYR-003 skipped"><skipped/></testcase>
  <testcase classname="misc" name="HTTP_200 and helper"/>
  <testcase classname="x" name="STR-1 and SYR-4 joint"><system-out>ok</system-out></testcase>
</testsuite></testsuites>"#;

    #[test]
    #[allow(non_snake_case)]
    fn test_SYR_020_junit_verdicts_by_id() {
        let rs = junit(XML, "r.xml").unwrap();
        let got: Vec<(&str, Option<Verdict>)> = rs.iter().map(|r| (r.item.as_str(), r.result)).collect();
        assert_eq!(
            got,
            vec![("SYR-001", Some(Verdict::Pass)), ("SYR-002", Some(Verdict::Fail)), ("SYR-003", Some(Verdict::Skip)),]
        );
    }

    #[test]
    fn json_records_are_validated() {
        assert!(json_lines(r#"{"item":"SYR-1","method":"T","kind":"verdict","result":"pass"}"#).is_ok());
        let e = json_lines(r#"{"item":"SYR-1","method":"X","kind":"verdict","result":"pass"}"#).unwrap_err();
        assert!(e.contains("line 1") && e.contains("method"));
        assert!(json_lines(r#"{"item":"SYR-1","method":"T","kind":"measurement","metric":"t"}"#).is_err());
        assert!(json_lines(r#"{"item":"SYR-1","method":"T","kind":"verdict","result":"pass","extra":1}"#).is_err());
    }
}
