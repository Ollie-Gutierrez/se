#![allow(non_snake_case)]
//! IF-007 through the binary: every file under knowledge/prompts is loaded
//! by the brief compiler — a brief compiles for its role and the session
//! the compiler writes carries the prompt file's text — and every se_*
//! tool a prompt names in backticks is registered in the maki adapter and
//! listed in the harness template's provided_tools array, which the check
//! reads as a TOML array so a wrapped entry is as good as a one-line one,
//! while prose that merely mentions `se_` cannot fail it.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

const SEMP: &str = "# SEMP

## Test paths

- tests/**

## Toolchain files

- lint.conf

## Tailoring

| Process | How | Reason |
|---|---|---|
| Stakeholder needs and requirements | Full | |
| Architecture and design decisions | Full | |
| Verification and gate checks | Full | |
| Technical reviews | Full | |
| Configuration management and change control | Full | |
| Risk and assumption management | Full | |
| Tailoring | Full | |
| Corpus as a requirements source | N/A | Descoped per DEC-005
";

const ITEMS: &str = "# Requirements

## STR-001 Add numbers
source: brief
comply: full
rationale: r
class: functional
verify: T
criteria: `add 2 3` prints 5.

The calculator shall print the sum of two integers.
";

const TASKS: &str = "# Tasks

## TSK-001 Writer task
see: STR-001
status: todo
owns: src/writer.sh

## TSK-002 Implementer task
see: STR-001
status: todo
owns: src/implementer.sh

## TSK-003 Review task
see: STR-001
status: todo
owns: src/review.sh
";

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every file under knowledge/prompts, sorted so failures name one file.
fn prompt_files() -> Vec<PathBuf> {
    let dir = repo().join("knowledge/prompts");
    let mut ps: Vec<PathBuf> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).collect();
    ps.sort();
    assert!(!ps.is_empty(), "no prompt files under knowledge/prompts");
    ps
}

mod common;

impl std::ops::Deref for common::TempProject {
    type Target = Path;
    fn deref(&self) -> &Path {
        self.path()
    }
}

impl AsRef<Path> for common::TempProject {
    fn as_ref(&self) -> &Path {
        self.path()
    }
}

fn project(_name: &str) -> common::TempProject {
    let root = common::TempProject::new();
    std::fs::create_dir_all(root.join("se")).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    for (p, s) in [
        ("se/project-plan.md", SEMP),
        ("se/requirements.md", ITEMS),
        ("se/tasks.md", TASKS),
        ("lint.conf", "strict\n"),
        (".gitignore", "se/.results/\nse/.runs/\n"),
    ] {
        std::fs::write(root.join(p), s).unwrap();
    }
    let ok = Command::new("sh")
        .arg("-c")
        .arg("git init -q && git config user.name t && git config user.email t@t && git add -A && git commit -qm init")
        .current_dir(&root)
        .status()
        .unwrap()
        .success();
    assert!(ok);
    root
}

/// The task phase whose session runs each role, and the fixture task seeded
/// for it. A prompt file naming a role no phase runs fails here, which is
/// the point: the compiler must load every prompt under knowledge/prompts.
fn session_of(role: &str) -> (&'static str, &'static str) {
    match role {
        "test-engineer" => ("writer", "TSK-001"),
        "implementer" => ("implementer", "TSK-002"),
        "assessor" => ("review", "TSK-003"),
        other => panic!(
            "no task phase runs the {other} role; knowledge/prompts/{other}.md is not loaded by the brief compiler"
        ),
    }
}

/// The persisted task state, `se/.runs/<TSK>/state.json`, pinned to `phase`.
fn seed(root: &Path, task: &str, phase: &str) {
    let dir = root.join("se/.runs").join(task);
    std::fs::create_dir_all(&dir).unwrap();
    let st = serde_json::json!({
        "task": task,
        "phase": phase,
        "run": null,
        "seq": 0,
        "start_tree": null,
        "locked": {},
        "locked_tree": null,
        "writer_failures": 0,
        "impl_failures": 0,
        "review_failures": 0,
        "escalated": false,
        "feedback": [],
        "log": [],
        "reason": null,
    });
    std::fs::write(dir.join("state.json"), st.to_string()).unwrap();
}

fn se(root: &Path, args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_se"))
        .args(args)
        .current_dir(root)
        .env_remove("SE_ROOT")
        .env("XDG_CONFIG_HOME", root.join("no-global-config"))
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)),
    )
}

fn read(root: &Path, p: &str) -> String {
    std::fs::read_to_string(root.join(p)).unwrap()
}

/// IF-007: compiling a session for each prompt file's role writes a brief
/// for that role and the prompt text the file holds.
#[test]
fn test_IF_007_every_prompt_loads_through_the_brief_compiler() {
    for p in prompt_files() {
        let role = p.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
        let (phase, task) = session_of(role);
        let root = project(role);
        seed(&root, task, phase);
        let (code, out) = se(&root, &["step", "--task", task, "--json"]);
        assert_eq!(code, 0, "se step for {role} failed: {out}");
        let a: Value = serde_json::from_str(out.trim()).unwrap();
        assert_eq!(a["role"], role, "the brief compiler does not run the {role} role: {a}");
        let brief = read(&root, a["brief_path"].as_str().expect("action carries brief_path"));
        assert!(brief.contains(task), "no brief compiled for the {role} session");
        assert!(brief.contains(&format!("Role: {role}.")), "the brief for {role} names no role");
        let prompt = read(&root, a["prompt_path"].as_str().expect("action carries prompt_path"));
        let text = std::fs::read_to_string(&p).unwrap();
        assert!(prompt.contains(text.trim()), "the {role} session prompt is not the text of {}", p.display());
        let _ = std::fs::remove_dir_all(&root);
    }
}

/// The `provided_tools` entry of the harness template, read as a TOML array:
/// the assignment may wrap over lines, so its text is gathered from
/// `provided_tools` to the closing bracket and the quoted names in it are
/// collected, whatever line breaks the entry takes.
fn provided_tools(harness: &str) -> Vec<String> {
    let mut text = String::new();
    let mut begun = false;
    for l in harness.lines() {
        if !begun {
            let Some((_, after)) = l.split_once("provided_tools").and_then(|(_, r)| r.split_once('=')) else {
                continue;
            };
            begun = true;
            text.push_str(after);
        } else {
            text.push(' ');
            text.push_str(l);
        }
        if text.contains(']') {
            break;
        }
    }
    assert!(begun, "knowledge/harnesses/maki.toml lists provided_tools");
    let mut names = Vec::new();
    let mut rest = text.split(']').next().unwrap_or_default();
    while let Some((_, quoted)) = rest.split_once('"') {
        let Some((name, tail)) = quoted.split_once('"') else { break };
        names.push(name.to_owned());
        rest = tail;
    }
    names
}

/// The `se_*` tool names a prompt writes in backticks: a tool the prompt
/// offers the session, as distinct from prose that happens to mention `se_`
/// something, which cannot trigger a failure here.
fn backticked_se_tools(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (i, span) in text.split('`').enumerate() {
        if i % 2 == 0 {
            continue; // prose between the backticked spans
        }
        let Some(word) = span.split_whitespace().next() else { continue };
        let Some(tool) = word.strip_prefix("se_") else { continue };
        if !tool.is_empty() && tool.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            out.push(word.to_owned());
        }
    }
    out
}

/// IF-007: every se_* tool a prompt names in backticks is registered in the
/// maki adapter and listed in the provided_tools array, so sessions can
/// actually call it.
#[test]
fn test_IF_007_every_se_tool_a_prompt_names_is_registered_and_offered() {
    let lua = std::fs::read_to_string(repo().join("adapters/maki/lua/se.lua")).unwrap();
    let harness = std::fs::read_to_string(repo().join("knowledge/harnesses/maki.toml")).unwrap();
    let provided = provided_tools(&harness);
    assert!(!provided.is_empty(), "provided_tools lists at least one tool");
    let mut named = 0;
    for p in prompt_files() {
        let text = std::fs::read_to_string(&p).unwrap();
        for tool in backticked_se_tools(&text) {
            named += 1;
            assert!(
                lua.contains(&format!("name = \"{tool}\"")),
                "adapters/maki/lua/se.lua does not register {tool}, which {} names",
                p.display()
            );
            assert!(
                provided.contains(&tool),
                "knowledge/harnesses/maki.toml does not list {tool} in provided_tools, which {} names",
                p.display()
            );
        }
    }
    assert!(named > 0, "no prompt under knowledge/prompts names an se_* tool in backticks; the check is vacuous");
}
