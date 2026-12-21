#![allow(non_snake_case)]
//! IF-007: the files knowledge provides load in the shapes their consumers need.

use se_core::harness::Template;
use se_core::item::{Attr, Id, Item};
use se_core::lint::{SolutionTerms, lint_item};
use se_core::runner;
use std::path::PathBuf;

fn knowledge() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../knowledge")
}

/// A minimal project the brief compiler can compile a brief from.
fn brief_project() -> PathBuf {
    let root = std::env::temp_dir().join(format!("se-if007-brief-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("se")).unwrap();
    std::fs::write(root.join("se/project-plan.md"), "# SEMP\n\n## Test paths\n\n- tests/**\n").unwrap();
    std::fs::write(
        root.join("se/requirements.md"),
        "# Requirements\n\n## STR-001 Sample\nsource: brief\nclass: functional\nverify: T\ncriteria: The sample holds.\n\nThe system shall sample.\n",
    )
    .unwrap();
    std::fs::write(
        root.join("se/tasks.md"),
        "# Tasks\n\n## TSK-001 Sample task\nsee: STR-001\nstatus: todo\nowns: src/**\n",
    )
    .unwrap();
    root
}

/// Every file under knowledge/prompts, sorted so failures name one file.
fn prompt_files() -> Vec<PathBuf> {
    let dir = knowledge().join("prompts");
    let mut ps: Vec<PathBuf> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).collect();
    ps.sort();
    assert!(!ps.is_empty(), "no prompt files under knowledge/prompts");
    ps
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

    // Every file under knowledge/prompts is loaded by the brief compiler:
    // each is a plain-text prompt whose stem names a role, and a brief
    // compiles for that role.
    let fixture = brief_project();
    for p in prompt_files() {
        let text = std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
        assert!(!text.trim().is_empty(), "{} is empty", p.display());
        assert!(!text.contains('\0'), "{} is not plain text", p.display());
        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
        let role = runner::Role::parse(stem)
            .unwrap_or_else(|| panic!("{stem} is not a role the brief compiler compiles a brief for"));
        let brief = runner::brief(&fixture, &Id::new("TSK", 1), role)
            .unwrap_or_else(|e| panic!("no brief compiles for {stem}: {e}"));
        assert!(brief.contains("TSK-001"), "the brief for {stem} carries no task");
        assert!(brief.contains(&format!("Role: {stem}.")), "the brief for {stem} names no role");
    }
    let _ = std::fs::remove_dir_all(&fixture);

    let t = Template::load("maki", Some(&k.join("harnesses/maki.toml"))).expect("template parses");
    assert!(!t.command.is_empty());
    let all = t.command.iter().chain(&t.model_args).chain(t.env.values());
    for placeholder in all.flat_map(|a| placeholders(a)) {
        assert!(ACTION_VARS.contains(&placeholder.as_str()), "unknown placeholder {{{placeholder}}}");
    }
}
