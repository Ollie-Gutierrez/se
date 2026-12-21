#![allow(non_snake_case)]
//! IF-003: the evidence adapters produce records that validate against the
//! record schema, and a record that breaks the schema is rejected.

mod common;

use se_core::evidence::{self, Kind, Record, Verdict};
use se_core::plan::Plan;
use std::path::Path;

const SEMP: &str = "# SEMP

## Evidence adapters

| Name | Input | Command | Fixture |
|---|---|---|---|
| junit | se/.results/**/*.xml | builtin:junit | - |
| json | se/.results/**/*.jsonl | builtin:json | - |
| csv | se/.results/**/*.csv | sh tools/csv-adapter | tools/csv-fixture |
";

const JUNIT: &str = r#"<testsuite><testcase classname="save" name="test_STR_001_saves"/><testcase classname="save" name="test_STR_002_fast"><failure/></testcase></testsuite>
"#;

const MEASURE: &str = "{\"item\":\"STR-002\",\"method\":\"T\",\"kind\":\"measurement\",\"metric\":\"save\",\"samples\":[10,20,30],\"unit\":\"ms\"}\n";

const EXPECTED: &str = "{\"item\":\"STR-003\",\"method\":\"T\",\"kind\":\"measurement\",\"metric\":\"startup\",\"value\":800,\"unit\":\"ms\"}\n";

const CSV_ADAPTER: &str = r#"#!/bin/sh
while IFS=, read -r item metric value unit; do
  printf '{"item":"%s","method":"T","kind":"measurement","metric":"%s","value":%s,"unit":"%s"}\n' "$item" "$metric" "$value" "$unit"
done < "$1"
"#;

fn scratch() -> common::TempProject {
    let proj = common::TempProject::new();
    let root = proj.path();
    for d in ["se/.results/full", "tools/csv-fixture"] {
        std::fs::create_dir_all(root.join(d)).unwrap();
    }
    proj
}

#[test]
fn test_IF_003_adapters_validate_records_and_reject_a_broken_one() {
    let proj = scratch();
    let root = proj.path().to_path_buf();
    let w = |p: &str, s: &str| std::fs::write(root.join(p), s).unwrap();
    w("se/.results/full/junit.xml", JUNIT);
    w("se/.results/full/measure.jsonl", MEASURE);
    w("se/.results/full/startup.csv", "STR-003,startup,800,ms\n");
    w("tools/csv-adapter", CSV_ADAPTER);
    w("tools/csv-fixture/input.csv", "STR-003,startup,800,ms\n");
    w("tools/csv-fixture/expected.jsonl", EXPECTED);
    let plan = Plan::parse(SEMP);

    // the command adapter runs against its fixture and reproduces it
    let problems = evidence::check_fixtures(&root, &plan);
    assert!(problems.is_empty(), "{problems:?}");

    // every adapter produces records, and they all validate against the schema
    let defs = evidence::adapters(&plan).unwrap();
    assert_eq!(defs.len(), 3, "{defs:?}");
    for d in &defs {
        let input = match d.name.as_str() {
            "junit" => "se/.results/full/junit.xml",
            "json" => "se/.results/full/measure.jsonl",
            "csv" => "se/.results/full/startup.csv",
            other => panic!("unexpected adapter '{other}'"),
        };
        let records = evidence::run_adapter(&root, &d.adapter, Path::new(input)).unwrap();
        assert!(!records.is_empty(), "{} produced no records", d.name);
        for r in &records {
            assert!(r.validate().is_ok(), "a record from {} does not validate: {r:?}", d.name);
        }
    }
    // se parses a results directory it owns and stores the records
    let dir = root.join("se/.results/full");
    let c = evidence::ingest(&root, &plan, &dir, Some("fp"));
    assert!(c.problems.is_empty(), "{:?}", c.problems);
    evidence::store(&root, "full", &c.records).unwrap();
    let c = evidence::collect(&root, &plan);
    assert!(c.problems.is_empty(), "{:?}", c.problems);
    let pass = c.records.iter().find(|r| r.item == "STR-001" && r.kind == Kind::Verdict);
    assert_eq!(pass.unwrap().result, Some(Verdict::Pass));
    let fail = c.records.iter().find(|r| r.item == "STR-002" && r.kind == Kind::Verdict);
    assert_eq!(fail.unwrap().result, Some(Verdict::Fail));
    let save = c.records.iter().find(|r| r.item == "STR-002" && r.metric.as_deref() == Some("save"));
    assert!(save.is_some(), "the json adapter: {:?}", c.records);
    let startup = c.records.iter().find(|r| r.item == "STR-003" && r.metric.as_deref() == Some("startup"));
    assert!(startup.is_some(), "the command adapter: {:?}", c.records);

    // a record that breaks the schema is rejected, not collected
    w(
        "se/.results/full/broken.jsonl",
        "{\"item\":\"STR-004\",\"method\":\"X\",\"kind\":\"verdict\",\"result\":\"pass\"}\n",
    );
    let c = evidence::ingest(&root, &plan, &dir, Some("fp"));
    assert!(c.records.iter().all(|r| r.item != "STR-004"), "the broken record is dropped: {:?}", c.records);
    assert!(
        c.problems.iter().any(|p| p.contains("method 'X' must be one of")),
        "the violation is reported: {:?}",
        c.problems
    );
    let mut bad = Record::verdict("STR-004", "T", Verdict::Pass);
    bad.result = None;
    assert!(bad.validate().is_err(), "a verdict without a result breaks the schema");
}
