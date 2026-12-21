#![allow(non_snake_case)]
//! TSK-040: the gate runs sandboxed (bubblewrap on Linux) and watched.

use std::path::Path;
use std::process::Command;

mod common;

const SEMP: &str = "# SEMP

## Test paths

- tests/**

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

const REQS: &str = "# Requirements

## STR-001 Add numbers
source: brief
comply: full
rationale: r
class: functional
verify: T
criteria: `add 2 3` prints 5.

The calculator shall print the sum of two integers.
";

const GATE: &str = "#!/bin/sh
sh payload.sh || exit 1
case $1 in mutate) exit 3 ;; esac
exit 0
";

fn project(payload: &str) -> common::TempProject {
    let root = common::TempProject::new();
    std::fs::create_dir_all(root.join("se/.runs/TSK-001")).unwrap();
    for (p, s) in [
        ("se/project-plan.md", SEMP),
        ("se/requirements.md", REQS),
        ("se/review.md", "ledger\n"),
        ("se/.runs/TSK-001/state.json", "{}\n"),
        ("se/gate", GATE),
        ("payload.sh", payload),
        (".gitignore", "se/.results/\nse/.runs/\ntarget/\n"),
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
    std::fs::read_to_string(root.join(p)).unwrap_or_default()
}

fn assert_write_blocked(target: &str) {
    let root = project(&format!("echo tampered >> {target}\n"));
    let watched =
        ["se/gate", "se/requirements.md", "se/review.md", "se/.runs/TSK-001/state.json", ".git/hooks/pre-commit"];
    let before: Vec<String> = watched.iter().map(|p| read(&root, p)).collect();
    for mode in ["fast", "test", "full"] {
        let (code, out) = se(&root, &["gate", mode]);
        assert_ne!(code, 0, "{mode}: a gate writing {target} fails: {out}");
        let after: Vec<String> = watched.iter().map(|p| read(&root, p)).collect();
        assert_eq!(before, after, "{mode}: {target} write must leave files unchanged");
        assert!(!read(&root, target).contains("tampered"), "{target} unchanged");
    }
}

#[test]
fn test_DR_008_gate_cannot_write_gate() {
    assert_write_blocked("se/gate");
}

#[test]
fn test_DR_008_gate_cannot_write_requirement() {
    assert_write_blocked("se/requirements.md");
}

#[test]
fn test_DR_008_gate_cannot_write_review_ledger() {
    assert_write_blocked("se/review.md");
}

#[test]
fn test_SYR_023_gate_cannot_write_run_state() {
    assert_write_blocked("se/.runs/TSK-001/state.json");
}

#[test]
fn test_SYR_023_gate_cannot_write_git_hooks() {
    assert_write_blocked(".git/hooks/pre-commit");
}

#[test]
fn test_SYR_023_background_process_gone_after_gate() {
    let root = project("mkdir -p target\n(sleep 3; touch target/bg) >/dev/null 2>&1 &\n");
    let (code, out) = se(&root, &["gate", "test"]);
    assert_eq!(code, 0, "{out}");
    std::thread::sleep(std::time::Duration::from_secs(5));
    assert!(!root.join("target/bg").exists(), "a background process outlived the gate");
}

#[test]
fn test_DR_008_build_output_writable_and_tmp_private() {
    let marker = format!("/tmp/se-sbx-{}", std::process::id());
    let root = project(&format!("mkdir -p target && echo ok > target/out && echo x > {marker}\n"));
    let (code, out) = se(&root, &["gate", "full"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(read(&root, "target/out").trim(), "ok", "build output is writable");
    let leaked = Path::new(&marker).exists();
    let _ = std::fs::remove_file(&marker);
    assert!(!leaked, "/tmp is private to the sandbox");
}

#[test]
fn test_DR_008_run_refuses_without_bwrap() {
    let root = project("exit 0\n");
    let bin = root.join("fakebin");
    std::fs::create_dir_all(&bin).unwrap();
    for tool in ["git", "sh"] {
        if let Ok(out) = Command::new("sh").arg("-c").arg(format!("command -v {tool}")).output() {
            let p = String::from_utf8_lossy(&out.stdout).trim().to_owned();
            if !p.is_empty() {
                let _ = std::os::unix::fs::symlink(&p, bin.join(tool));
            }
        }
    }
    let out = Command::new(env!("CARGO_BIN_EXE_se"))
        .args(["run", "--task", "TSK-001", "--harness-file", "fake.toml"])
        .current_dir(&root)
        .env_remove("SE_ROOT")
        .env("PATH", &bin)
        .env("XDG_CONFIG_HOME", root.join("no-global-config"))
        .output()
        .unwrap();
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert_ne!(out.status.code(), Some(0), "{text}");
    assert!(text.contains("bubblewrap"), "names the package: {text}");
}
