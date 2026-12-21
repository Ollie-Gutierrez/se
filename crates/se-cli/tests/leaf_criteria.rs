//! Leaf criteria overridden for the core (DR-006).
#![allow(non_snake_case)]

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn se_in(root: &Path, args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_se"))
        .args(args)
        .current_dir(root)
        .env_remove("SE_ROOT")
        .env_remove("SE_CORPUS")
        .output()
        .unwrap();
    assert!(out.status.success(), "se {args:?} failed: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn se(args: &[&str]) -> String {
    se_in(&repo(), args)
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            copy(&p, &to.join(e.file_name()));
        } else {
            std::fs::copy(&p, to.join(e.file_name())).unwrap();
        }
    }
}

/// The brief-size measure the split trigger uses: four characters a token.
fn tokens(brief: &str) -> usize {
    brief.chars().count() / 4
}

#[test]
fn DR_006_project_plan_records_override_reason_and_split_trigger() {
    let plan = std::fs::read_to_string(repo().join("se/project-plan.md")).unwrap();
    let section = plan.split("## Leaf criteria").nth(1).expect("no `## Leaf criteria` section");
    let section = section.split("\n## ").next().unwrap();
    assert!(section.contains("EL-001"), "section does not name EL-001");
    // Any reason text counts, not a fixed word: with the element ID and the
    // trigger removed, the section must still say something of its own.
    let reason = section.replace("EL-001", "").replace("20000", "");
    assert!(reason.split_whitespace().count() >= 5, "section gives no reason beyond the element ID and trigger");
    assert!(section.contains("20000"), "section does not state the 20000-token split trigger");
    assert!(section.to_lowercase().contains("split"), "section does not state the split");
}

#[test]
fn DR_006_every_task_brief_stays_under_20000_tokens() {
    let tasks = std::fs::read_to_string(repo().join("se/tasks.md")).unwrap();
    let ids: Vec<&str> = tasks
        .lines()
        .filter_map(|l| l.strip_prefix("## "))
        .filter_map(|l| l.split_whitespace().next())
        .filter(|w| w.starts_with("TSK-"))
        .collect();
    assert!(!ids.is_empty(), "no tasks found");
    for id in ids {
        for role in ["test-engineer", "implementer", "assessor"] {
            let raw = se(&["brief", "--json", id, "--role", role]);
            let v: serde_json::Value = serde_json::from_str(raw.trim()).unwrap();
            let brief = match v["brief"].as_str() {
                Some(b) => b.to_string(),
                None => se(&["brief", id, "--role", role]),
            };
            let tokens = tokens(&brief);
            assert!(tokens <= 20000, "{id} brief for {role} is {tokens} tokens, over 20000");
        }
    }
}

/// DR-006: the split trigger fires — a fixture task whose brief passes
/// 20000 tokens fails the brief-size check, so an element that size splits.
#[test]
fn DR_006_brief_passing_20000_tokens_fails_the_brief_size_check() {
    let root = std::env::temp_dir().join(format!("se-dr006-big-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    copy(&repo().join("tests/fixtures/projects/basic"), &root);
    // One task whose own statement is large enough that the compiled brief
    // crosses the trigger for every role.
    let big = "The oversized element shall hold every requirement it owns in one reviewable place. ".repeat(1400);
    let tasks = std::fs::read_to_string(root.join("se/tasks.md")).unwrap();
    std::fs::write(
        root.join("se/tasks.md"),
        format!("{tasks}\n## TSK-900 Oversized element\nsee: SYR-001\nstatus: todo\nowns: src/**\n\n{big}\n"),
    )
    .unwrap();
    for role in ["test-engineer", "implementer", "assessor"] {
        let raw = se_in(&root, &["brief", "--json", "TSK-900", "--role", role]);
        let v: serde_json::Value = serde_json::from_str(raw.trim()).unwrap();
        let brief = v["brief"].as_str().expect("--json carries the brief");
        let tokens = tokens(brief);
        assert!(
            tokens > 20000,
            "the fixture brief for {role} is only {tokens} tokens; the size check must fail past 20000"
        );
    }
    let _ = std::fs::remove_dir_all(&root);
}
