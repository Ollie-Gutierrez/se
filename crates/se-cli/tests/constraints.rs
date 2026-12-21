#![allow(non_snake_case)]
//! Design constraints: every command speaks JSON (DR-003) and the write
//! allowlist is computed by the core, never by an adapter (DR-004).

use serde_json::Value;
use std::path::Path;
use std::process::Command;

const SEMP: &str = "# SEMP

## Test paths

- tests/**

## Toolchain files

- lint.conf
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

## TSK-001 Add
see: STR-001
status: todo
owns: src/add.sh
";

const GATE: &str = "#!/bin/sh\nexit 0\n";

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
        ("se/stakeholders.md", "# Stakeholders\n\n## STK-001 Owner\ninterest: high\ninfluence: high\n"),
        (
            "se/needs.md",
            "# Needs\n\n## NEED-001 Sum\nsource: STK-001\nrationale: r\npriority: must\nvalidate: v\ngroup: function\n\nThe stakeholders need the system to add.\n",
        ),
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

/// Runs se; returns exit code and stdout.
fn se(root: &Path, args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_se"))
        .args(args)
        .current_dir(root)
        .env_remove("SE_ROOT")
        .env_remove("SE_CORPUS")
        .env("XDG_CONFIG_HOME", root.join("no-global-config"))
        .output()
        .unwrap();
    (out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Subcommand names listed under "Commands:" in `se <prefix> --help`.
fn commands(root: &Path, prefix: &[&str]) -> Vec<String> {
    let mut a = prefix.to_vec();
    a.push("--help");
    let (_, out) = se(root, &a);
    out.lines()
        .skip_while(|l| !l.starts_with("Commands:"))
        .skip(1)
        .take_while(|l| !l.trim().is_empty())
        .filter_map(|l| l.split_whitespace().next().map(str::to_owned))
        .filter(|c| c != "help")
        .collect()
}

/// Every leaf command path, e.g. "status", "item show".
fn leaves(root: &Path, prefix: Vec<String>) -> Vec<String> {
    let p: Vec<&str> = prefix.iter().map(String::as_str).collect();
    let subs = commands(root, &p);
    if subs.is_empty() {
        return vec![prefix.join(" ")];
    }
    subs.into_iter()
        .flat_map(|s| {
            let mut next = prefix.clone();
            next.push(s);
            leaves(root, next)
        })
        .collect()
}

/// Arguments that parse for each command; the outcome may be an error, which must be JSON too.
fn invocation(cmd: &str) -> Option<&'static [&'static str]> {
    Some(match cmd {
        "ref" => &["ref", "strr"],
        "check" => &["check"],
        "lint" => &["lint"],
        "status" => &["status"],
        "fmt" => &["fmt", "--check"],
        "impact" => &["impact", "STR-001"],
        "trace" => &["trace"],
        "item add" => &["item", "add", "STR", "--title", "Sub", "--body", "The calculator shall subtract."],
        "item update" => &["item", "update", "STR-001", "--title", "Add two numbers"],
        "item retire" => &["item", "retire", "STR-999", "--reason", "r"],
        "item list" => &["item", "list"],
        "item show" => &["item", "show", "STR-001"],
        "baseline report" => &["baseline", "report", "a", "b"],
        "involvement set" => &["involvement", "set", "root", "agents"],
        "question add" => &["question", "add", "--node", "root", "What range?"],
        "question list" => &["question", "list"],
        "question answer" => &["question", "answer", "QST-1", "Any integer."],
        "elicit need" => &["elicit", "need", "--question", "QST-1", "--text", "Any integer."],
        "need playback" => &["need", "playback", "NEED-001"],
        "gate" => &["gate", "fast"],
        "evidence" => &["evidence"],
        "sign" => &["sign", "STR-001", "--result", "pass", "--by", "t"],
        "vcrm" => &["vcrm"],
        "next" => &["next"],
        "step" => &["step", "--task", "TSK-001"],
        "report" => &["report", "TSK-001/999-none"],
        "allowed" => &["allowed", "--run", "TSK-001/999-none", "src/add.sh"],
        "run" => &["run", "--task", "TSK-999"],
        "review check" => &["review", "check", "SRR"],
        "reopen" => &["reopen"],
        "brief" => &["brief", "TSK-001"],
        _ => return None,
    })
}

#[test]
fn test_DR_003_every_command_emits_schema_versioned_json() {
    let root = project("json");
    let all = leaves(&root, vec![]);
    assert!(all.len() > 10, "commands read from help: {all:?}");
    let mut bad = Vec::new();
    for cmd in &all {
        let args = invocation(cmd).unwrap_or_else(|| panic!("no JSON check for command '{cmd}'; add one"));
        let mut a = args.to_vec();
        a.push("--json");
        let (code, out) = se(&root, &a);
        match serde_json::from_str::<Value>(out.trim()) {
            Ok(v) if v.get("schema").is_some() => {}
            Ok(_) => bad.push(format!("se {} --json has no schema field: {out}", args.join(" "))),
            Err(e) => bad.push(format!("se {} --json (exit {code}) is not JSON: {e}: {out}", args.join(" "))),
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn test_DR_004_core_answers_allowlist_and_adapter_holds_no_rule() {
    let root = project("allow");
    let (_, out) = se(&root, &["step", "--task", "TSK-001", "--json"]);
    let a: Value = serde_json::from_str(out.trim()).unwrap_or_else(|e| panic!("{e}: {out}"));
    let run = a["run_id"].as_str().unwrap();

    let (code, out) = se(&root, &["allowed", "--run", run, "src/add.sh", "--json"]);
    let v: Value = serde_json::from_str(out.trim()).unwrap();
    assert_eq!((code, v["ok"].clone()), (0, Value::Bool(true)), "{out}");

    let (code, out) = se(&root, &["allowed", "--run", run, "src/other.sh", "--json"]);
    let v: Value = serde_json::from_str(out.trim()).unwrap();
    assert_eq!((code, v["ok"].clone()), (1, Value::Bool(false)), "{out}");
    assert!(v["reason"].as_str().is_some_and(|r| !r.is_empty()), "{out}");

    let lua = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../adapters/maki/lua");
    let mut seen = 0;
    let mut stack = vec![lua.clone()];
    let mut files = Vec::new();
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else {
                files.push(p);
            }
        }
    }
    for p in files {
        let Ok(src) = std::fs::read_to_string(&p) else { continue };
        seen += 1;
        for rule in ["write_allow", "write_deny", "**", "Test paths", "Toolchain files", "owns"] {
            assert!(!src.contains(rule), "{} holds an allowlist rule ({rule})", p.display());
        }
    }
    assert!(seen > 0, "no adapter sources in {}", lua.display());
    let se_lua = std::fs::read_to_string(lua.join("se.lua")).unwrap();
    assert!(se_lua.contains("\"allowed\", \"--run\""), "the adapter asks the core");
}
