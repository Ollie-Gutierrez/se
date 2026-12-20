//! Leaf criteria overridden for the core (DR-006).
#![allow(non_snake_case)]

use std::path::PathBuf;
use std::process::Command;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn se(args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_se"))
        .args(args)
        .current_dir(repo())
        .env_remove("SE_ROOT")
        .env_remove("SE_CORPUS")
        .output()
        .unwrap();
    assert!(out.status.success(), "se {args:?} failed: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn DR_006_project_plan_records_override_reason_and_split_trigger() {
    let plan = std::fs::read_to_string(repo().join("se/project-plan.md")).unwrap();
    let section = plan.split("## Leaf criteria").nth(1).expect("no `## Leaf criteria` section");
    let section = section.split("\n## ").next().unwrap();
    assert!(section.contains("EL-001"), "section does not name EL-001");
    assert!(section.contains("cohesive"), "section gives no reason for the override");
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
            let raw = se(&["--json", "brief", id, "--role", role]);
            let v: serde_json::Value = serde_json::from_str(raw.trim()).unwrap();
            let brief = match v["brief"].as_str() {
                Some(b) => b.to_string(),
                None => se(&["brief", id, "--role", role]),
            };
            let tokens = brief.chars().count() / 4;
            assert!(tokens <= 20000, "{id} brief for {role} is {tokens} tokens, over 20000");
        }
    }
}
