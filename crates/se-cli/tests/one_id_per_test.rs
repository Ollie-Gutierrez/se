#![allow(non_snake_case)]
//! SYR-024: a test counts for one requirement ID; the writer check needs a
//! test whose name carries the ID; implementer paths must not overlap test paths.

use serde_json::Value;
use std::path::Path;
use std::process::Command;

mod common;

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
| Corpus as a requirements source | N/A | Descoped per DEC-005 |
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

## STR-002 Subtract numbers
source: brief
comply: full
rationale: r
class: functional
verify: T
criteria: `sub 5 3` prints 2.

The calculator shall print the difference of two integers.
";

const GATE: &str = r#"#!/bin/sh
fast() { grep -q strict lint.conf; }
tests() {
  out="$SE_RESULTS/junit.xml"; echo '<testsuite>' > "$out"; trc=0
  for f in tests/*.sh; do
    [ -e "$f" ] || continue; n=$(basename "$f" .sh)
    if sh "$f" >/dev/null 2>&1; then echo "<testcase name=\"$n\"/>" >> "$out"
    else echo "<testcase name=\"$n\"><failure/></testcase>" >> "$out"; trc=1; fi
  done
  echo '</testsuite>' >> "$out"; return $trc
}
case $1 in
  fast) fast ;;
  test) tests ;;
  full) rc=0; fast || rc=1; tests || rc=1; exit $rc ;;
  mutate) exit 3 ;;
esac
"#;

const ADD_TEST: &str = "[ \"$(sh src/add.sh 2 3)\" = 5 ]\n";

fn project(tasks: &str) -> common::TempProject {
    let root = common::TempProject::new();
    std::fs::create_dir_all(root.join("se")).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    for (p, s) in [
        ("se/project-plan.md", SEMP),
        ("se/requirements.md", ITEMS),
        ("se/tasks.md", tasks),
        ("se/gate", GATE),
        ("lint.conf", "strict\n"),
        (".gitignore", "se/.results/\nse/.runs/\n"),
    ] {
        std::fs::write(root.join(p), s).unwrap();
    }
    let ok = Command::new("sh")
        .arg("-c")
        .arg("chmod +x se/gate && git init -q && git config user.name t && git config user.email t@t && git add -A && git commit -qm init")
        .current_dir(&root)
        .status()
        .unwrap()
        .success();
    assert!(ok);
    root
}

fn json(root: &Path, args: &[&str]) -> Value {
    let mut a = args.to_vec();
    a.push("--json");
    let out = Command::new(env!("CARGO_BIN_EXE_se"))
        .args(&a)
        .current_dir(root)
        .env_remove("SE_ROOT")
        .env("XDG_CONFIG_HOME", root.join("no-global-config"))
        .output()
        .unwrap();
    let s = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    serde_json::from_str(&s).unwrap_or_else(|e| panic!("{e}: {s}"))
}

fn write(root: &Path, p: &str, s: &str) {
    let f = root.join(p);
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(f, s).unwrap();
}

const TASKS: &str = "# Tasks

## TSK-001 Add
see: STR-001
status: todo
owns: src/add.sh
";

fn writer_report(root: &Path) -> Value {
    let a = json(root, &["step", "--task", "TSK-001"]);
    assert_eq!(a["role"], "test-engineer", "{a}");
    json(root, &["report", a["run_id"].as_str().unwrap()])
}

#[test]
fn test_SYR_024_multi_id_test_name_counts_for_none() {
    let root = project(TASKS);
    // Fails before implementation, but its name carries two IDs.
    write(&root, "tests/test_STR_001_and_STR_002_add.sh", ADD_TEST);
    let r = writer_report(&root);
    assert_eq!(r["phase"], "writer", "a multi-ID name satisfies nothing: {r}");
    assert!(r["failures"].as_array().is_some_and(|f| f.iter().any(|m| m.as_str().unwrap().contains("STR-001"))), "{r}");
}

#[test]
fn test_SYR_024_id_only_in_a_comment_counts_for_none() {
    let root = project(TASKS);
    write(&root, "tests/test_add.sh", &format!("# covers STR-001\n{ADD_TEST}"));
    let r = writer_report(&root);
    assert_eq!(r["phase"], "writer", "{r}");
    assert!(
        r["failures"]
            .as_array()
            .is_some_and(|f| f.iter().any(|m| m.as_str().unwrap().contains("no test names STR-001"))),
        "{r}"
    );
}

#[test]
fn test_SYR_024_implementer_paths_must_not_overlap_test_paths() {
    let root = project(&TASKS.replace("owns: src/add.sh", "owns: tests/**"));
    let a = json(&root, &["step", "--task", "TSK-001"]);
    assert_ne!(a["action"], "spawn", "an overlap is reported at step: {a}");
    assert!(a.to_string().contains("overlap"), "{a}");
}
