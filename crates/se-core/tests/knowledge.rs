#![allow(non_snake_case)]
//! IF-007: the files knowledge provides load in the shapes their consumers need.

use se_core::harness::Template;
use se_core::item::{Attr, Id, Item};
use se_core::lint::{SolutionTerms, lint_item};
use std::path::PathBuf;

fn knowledge() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../knowledge")
}

const ACTION_VARS: &[&str] =
    &["run_id", "prompt", "brief", "max_turns", "disallowed_tools", "tools", "model", "action_file", "root", "se_bin"];

fn placeholders(s: &str) -> Vec<String> {
    let mut out = vec![];
    let mut rest = s;
    while let Some(i) = rest.find('{') {
        let Some(j) = rest[i..].find('}') else { break };
        out.push(rest[i + 1..i + j].to_owned());
        rest = &rest[i + j + 1..];
    }
    out
}

#[test]
fn test_IF_007_knowledge_files_load() {
    let k = knowledge();

    let words = std::fs::read_to_string(k.join("lint/words.toml")).unwrap();
    let lists: toml::Table = toml::from_str(&words).expect("word lists parse");
    assert!(!lists.is_empty());
    let attrs = vec![Attr { key: "class".into(), value: "functional".into(), line: 2 }];
    let vague = Item {
        id: Id::new("SYR", 1),
        title: "T".into(),
        attrs,
        body: "The exporter shall usually write the export file quickly.".into(),
        file: "x.md".into(),
        line: 1,
    };
    let findings = lint_item(&vague, &SolutionTerms::new(vec![], vec![]));
    assert!(!findings.is_empty(), "a vague term is found through the word lists");

    for role in ["test-engineer", "implementer", "assessor"] {
        let p = k.join("prompts").join(format!("{role}.md"));
        let text = std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
        assert!(!text.trim().is_empty(), "{role} prompt is empty");
        assert!(!text.contains('\0'), "{role} prompt is not plain text");
    }

    let t = Template::load("maki", Some(&k.join("harnesses/maki.toml"))).expect("template parses");
    assert!(!t.command.is_empty());
    let all = t.command.iter().chain(&t.model_args).chain(t.env.values());
    for placeholder in all.flat_map(|a| placeholders(a)) {
        assert!(ACTION_VARS.contains(&placeholder.as_str()), "unknown placeholder {{{placeholder}}}");
    }
}
