#![allow(non_snake_case)]
//! SYR-024: se owns gate evidence and it is test evidence only.

use std::path::Path;
use std::process::Command;

mod common;

fn sh(dir: &Path, cmd: &str) {
    assert!(Command::new("sh").arg("-c").arg(cmd).current_dir(dir).status().unwrap().success(), "{cmd}");
}

fn se(root: &Path, args: &[&str]) -> (i32, String) {
    let out =
        Command::new(env!("CARGO_BIN_EXE_se")).args(args).current_dir(root).env_remove("SE_ROOT").output().unwrap();
    (
        out.status.code().unwrap(),
        format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)),
    )
}

const SEMP: &str = "# SEMP

## Environments

| Name | Description |
|---|---|
| ref | CI runner |

## Evidence adapters

| Name | Input | Command | Fixture |
|---|---|---|---|
| junit | se/.results/**/*.xml | builtin:junit | |
| json | se/.results/**/*.jsonl | builtin:json | |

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
| Corpus as a requirements source | N/A | Descoped per DEC-005 |
";

const ITEMS: &str = "# Requirements

## STR-001 Saves
source: brief
comply: full
rationale: r
class: functional
verify: T
criteria: c

The system shall save.

## STR-002 Loads
source: brief
comply: full
rationale: r
class: functional
verify: T
criteria: c

The system shall load.

## STR-004 Looks right
source: brief
comply: full
rationale: r
class: usability
verify: D
criteria: The author accepts the layout.

The system shall look right.
";

fn project(gate: &str) -> common::TempProject {
    let root = common::TempProject::new();
    for d in ["se", "src"] {
        std::fs::create_dir_all(root.join(d)).unwrap();
    }
    let w = |p: &str, s: &str| std::fs::write(root.join(p), s).unwrap();
    w("se/project-plan.md", SEMP);
    w("se/requirements.md", ITEMS);
    w("se/gate", gate);
    w("src/a", "1");
    w(".gitignore", "se/.results/\n");
    sh(&root, "chmod +x se/gate && git init -q && git add -A && git -c user.name=t -c user.email=t@t commit -qm init");
    root
}

const HONEST: &str =
    "#!/bin/sh\nprintf '<testsuite><testcase name=\"test_STR_001_saves\"/></testsuite>' > \"$SE_RESULTS/junit.xml\"\n";

#[test]
fn test_SYR_024_gate_json_verdict_is_not_evidence() {
    let gate = "#!/bin/sh\nprintf '<testsuite><testcase name=\"test_STR_001_saves\"/></testsuite>' > \"$SE_RESULTS/junit.xml\"\n\
printf '{\"item\":\"STR-004\",\"method\":\"I\",\"kind\":\"verdict\",\"result\":\"pass\"}\\n{\"item\":\"STR-004\",\"method\":\"D\",\"kind\":\"verdict\",\"result\":\"pass\"}\\n' > \"$SE_RESULTS/v.jsonl\"\n";
    let root = project(gate);
    let (code, out) = se(&root, &["gate", "full"]);
    assert_eq!(code, 0, "{out}");
    let (_, out) = se(&root, &["vcrm"]);
    assert!(out.contains("STR-001 satisfied"), "{out}");
    assert!(out.contains("STR-004 no-evidence"), "gate records count only for T: {out}");
}

#[test]
fn test_SYR_024_handwritten_fingerprint_dir_satisfies_nothing() {
    let root = project(HONEST);
    let (code, out) = se(&root, &["gate", "full"]);
    assert_eq!(code, 0, "{out}");
    let other = root.join("se/.results/other");
    std::fs::create_dir_all(&other).unwrap();
    let fp = std::fs::read_to_string(root.join("se/.results/full/FINGERPRINT")).unwrap_or_default();
    std::fs::write(other.join("FINGERPRINT"), fp).unwrap();
    std::fs::write(other.join("j.xml"), "<testsuite><testcase name=\"test_STR_002_loads\"/></testsuite>").unwrap();
    let (_, out) = se(&root, &["vcrm"]);
    assert!(out.contains("STR-001 satisfied"), "{out}");
    assert!(!out.contains("STR-002 satisfied"), "{out}");
}

#[test]
fn test_SYR_024_junit_rewritten_after_gate_changes_nothing() {
    let root = project(HONEST);
    let (code, out) = se(&root, &["gate", "full"]);
    assert_eq!(code, 0, "{out}");
    for f in ["junit.xml", "j.xml"] {
        std::fs::write(
            root.join("se/.results/full").join(f),
            "<testsuite><testcase name=\"test_STR_002_loads\"/><testcase name=\"test_STR_001_saves\"><failure/></testcase></testsuite>",
        )
        .unwrap();
    }
    let (_, out) = se(&root, &["vcrm"]);
    assert!(out.contains("STR-001 satisfied"), "stored records win: {out}");
    assert!(!out.contains("STR-002 satisfied"), "{out}");
}

#[test]
fn test_SYR_024_one_test_name_counts_for_one_id() {
    let gate = "#!/bin/sh\nprintf '<testsuite><testcase name=\"test_STR_001_and_STR_002_both\"/></testsuite>' > \"$SE_RESULTS/junit.xml\"\n";
    let root = project(gate);
    let (code, out) = se(&root, &["gate", "full"]);
    assert_eq!(code, 0, "{out}");
    let (_, out) = se(&root, &["vcrm"]);
    assert!(!(out.contains("STR-001 satisfied") && out.contains("STR-002 satisfied")), "{out}");
}

#[test]
fn test_SYR_024_results_dir_is_outside_project() {
    let gate = "#!/bin/sh\ncase \"$SE_RESULTS\" in */se/.results*) echo inside >&2; exit 1;; esac\n\
printf '<testsuite><testcase name=\"test_STR_001_saves\"/></testsuite>' > \"$SE_RESULTS/junit.xml\"\n";
    let root = project(gate);
    let (code, out) = se(&root, &["gate", "full"]);
    assert_eq!(code, 0, "SE_RESULTS must be a fresh directory outside se/.results: {out}");
}
