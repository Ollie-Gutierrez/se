#![allow(non_snake_case)]
//! CHG-049: the build output stays inside the project.
//!
//! SYR-023: before any gate, red-base or mutation run, se refuses a declared
//! build output whose path, at any component, is a symlink in the project or
//! in the exported copy, naming it, before `clean_copy` removes it and before
//! the sandbox creates and binds it — nothing behind the link may be deleted,
//! created or written. A build output that does not exist yet is fine.
//!
//! SYR-027: `red_in` removes the build output from its exported copy the way
//! `clean_copy` does, so a tracked, unignored marker under the build output
//! cannot make a red-base test red or green at the base: the base verdicts
//! must come from the code as it was, not from leftover build output.
//!
//! Failing now (the refusal and the removal do not exist yet):
//! - SYR-023: `test_SYR_023_gate_fast_refuses_a_build_output_through_a_symlink`,
//!   `test_SYR_023_implementer_report_refuses_a_build_output_through_a_symlink`,
//!   `test_SYR_023_gate_fast_refuses_a_symlinked_single_component_target`.
//! - SYR-027: `test_SYR_027_red_base_target_fail_marker_cannot_make_a_test_red`,
//!   `test_SYR_027_red_base_target_pass_marker_cannot_make_a_test_green`.

use serde_json::Value;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;

mod common;

/// No `## Build output` section: the default `target` is the build output.
const SEMP: &str = "# SEMP\n\n## Test paths\n\n- tests/**\n\n## Toolchain files\n\n- lint.conf\n";
/// Declares `build/out` as the build output: a two-component path whose first
/// component is the symlink under test.
const SEMP_BUILD: &str =
    "# SEMP\n\n## Test paths\n\n- tests/**\n\n## Toolchain files\n\n- lint.conf\n\n## Build output\n\n- build/out\n";
/// Every process tailored, so `se check` passes and a gate's exit is its own.
const TAILORING: &str = "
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
| Corpus as a requirements source | N/A | No corpus |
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
const TASKS: &str = "# Tasks\n\n## TSK-001 Add\nsee: STR-001\nstatus: todo\nowns: src/add.sh\n";
const TEST: &str = "[ \"$(sh src/add.sh 2 3)\" = 5 ]\n";
const TPATH: &str = "tests/test_STR_001_add.sh";
/// Every tests/*.sh becomes a JUnit test case in $SE_RESULTS/junit.xml.
const TESTS_FN: &str = r#"tests() {
  out="$SE_RESULTS/junit.xml"; echo '<testsuite>' > "$out"; trc=0
  for f in tests/*.sh; do
    [ -e "$f" ] || continue; n=$(basename "$f" .sh)
    if sh "$f" >/dev/null 2>&1; then echo "<testcase name=\"$n\"/>" >> "$out"
    else echo "<testcase name=\"$n\"><failure/></testcase>" >> "$out"; trc=1; fi
  done
  echo '</testsuite>' >> "$out"; return $trc
}
"#;
/// The product code after it shipped: correct.
const GOOD: &str = "echo $(($1 + $2))\n";
/// The product code before it shipped: wrong.
const BAD: &str = "echo 0\n";
/// Behaviour-identical to [`GOOD`]: the add code already worked at the base.
const GOOD_OLDER: &str = "echo $(($1+$2))\n";
const OWNER: &str = "owner\n";

/// The fixture gate. `build`, when given, names the build output a real build
/// step writes into (`build/out`, or the single-component `target`): `fast`
/// then writes `{build}/built`, so a gate that runs where it must not leaves a
/// file behind a symlink. Without it `fast` is a pure lint check.
fn gate(build: Option<&str>) -> String {
    let fast = match build {
        Some(b) => format!("fast() {{ mkdir -p {b}; echo built > {b}/built; grep -q strict lint.conf; }}"),
        None => "fast() { grep -q strict lint.conf; }".to_owned(),
    };
    format!(
        "#!/bin/sh\n{fast}\n{TESTS_FN}case $1 in\n  fast) fast ;;\n  test) tests ;;\n  full) rc=0; fast || rc=1; tests || rc=1; exit $rc ;;\n  mutate) exit 0 ;;\nesac\n"
    )
}

fn sh(root: &Path, cmd: &str) {
    assert!(Command::new("sh").arg("-c").arg(cmd).current_dir(root).status().unwrap().success(), "{cmd}");
}

fn out(root: &Path, cmd: &str) -> String {
    let o = Command::new("sh").arg("-c").arg(cmd).current_dir(root).output().unwrap();
    String::from_utf8_lossy(&o.stdout).trim().to_owned()
}

fn write(root: &Path, p: &str, s: &str) {
    let f = root.join(p);
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(f, s).unwrap();
}

/// Runs the `se` binary; returns the exit code and the combined output.
fn se_env(root: &Path, args: &[&str]) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_se"))
        .args(args)
        .current_dir(root)
        .env_remove("SE_ROOT")
        .env_remove("SE_ACTION")
        .env("XDG_CONFIG_HOME", root.join("no-global-config"))
        .output()
        .unwrap();
    (
        o.status.code().unwrap_or(-1),
        format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)),
    )
}

/// Runs the `se` binary with `--json`, parsing whatever JSON it prints, error
/// objects included.
fn json(root: &Path, args: &[&str]) -> Value {
    let mut a = args.to_vec();
    a.push("--json");
    let (_, s) = se_env(root, &a);
    serde_json::from_str(&s).unwrap_or_else(|e| panic!("{e}: {s}"))
}

fn project(semp: &str, gate_script: &str, ignore: &str) -> common::TempProject {
    let root = common::TempProject::new();
    std::fs::create_dir_all(root.join("se")).unwrap();
    for (p, s) in [
        ("se/project-plan.md", format!("{semp}{TAILORING}").as_str()),
        ("se/requirements.md", ITEMS),
        ("se/tasks.md", TASKS),
        ("se/gate", gate_script),
        ("lint.conf", "strict\n"),
        (".gitignore", ignore),
    ] {
        std::fs::write(root.join(p), s).unwrap();
    }
    sh(
        &root,
        "chmod +x se/gate && git init -q && git config user.name t && git config user.email t@t && git add -A && git commit -qm init",
    );
    root
}

/// The persisted task state, `se/.runs/<TSK>/state.json`.
fn state(root: &Path, task: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(root.join(format!("se/.runs/{task}/state.json"))).unwrap()).unwrap()
}

fn blob(root: &Path, p: &str) -> String {
    out(root, &format!("git hash-object -- {p}"))
}

/// Sorted names in `dir`, empty when it is gone: what the outside directory
/// holds, so a gate that deleted, created or wrote behind the link shows up.
fn entries(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = match std::fs::read_dir(dir) {
        Ok(rd) => rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect(),
        Err(_) => Vec::new(),
    };
    names.sort();
    names
}

/// A guarded temporary project holding the outside directory `dir`: `out/`
/// with `owner.txt` when the build output is `build/out`, `owner.txt` directly
/// when it is the single-component `target`.
fn outside_project(with_out: bool) -> (common::TempProject, std::path::PathBuf) {
    let guard = common::TempProject::new();
    let dir = guard.path().join("outside");
    if with_out {
        std::fs::create_dir_all(dir.join("out")).unwrap();
        std::fs::write(dir.join("out/owner.txt"), OWNER).unwrap();
    } else {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("owner.txt"), OWNER).unwrap();
    }
    (guard, dir)
}

/// Nothing behind the symlink was deleted, created or written, and the link
/// itself was never replaced: `sub` is the directory inside the outside one
/// holding `owner.txt` ("out" for `build/out`, "" for the single-component
/// `target`).
fn untouched(root: &Path, dir: &Path, link: &str, sub: &str) {
    let held = if sub.is_empty() { dir.to_path_buf() } else { dir.join(sub) };
    assert_eq!(entries(&held), ["owner.txt".to_owned()], "nothing behind the symlink may be created or deleted");
    assert_eq!(
        std::fs::read_to_string(held.join("owner.txt")).unwrap_or_default(),
        OWNER,
        "owner.txt behind the symlink must be untouched"
    );
    assert!(
        std::fs::symlink_metadata(root.join(link)).is_ok_and(|m| m.is_symlink()),
        "the symlink itself is never replaced"
    );
}

/// The answer is se's own refusal of the build output `name`, not an error of
/// the sandbox or the script. The answer is quoted without the system error
/// that the red check would take for a crash in this test's setup.
fn refused(text: &str, name: &str) {
    let shown = text.replace("No such file or directory", "<no such file>");
    assert!(
        text.contains("build output") && text.contains(name) && text.contains("symlink"),
        "se refuses the build output {name} as a symlink: {shown}"
    );
}

#[test]
fn test_SYR_023_a_build_output_inside_the_project_is_accepted() {
    let root = project(SEMP_BUILD, &gate(Some("build/out")), "se/.results/\nse/.runs/\nbuild/\n");
    let (code, text) = se_env(&root, &["gate", "fast", "--json"]);
    assert_eq!(code, 0, "an output that does not exist yet is fine: {text}");
    assert!(root.join("build/out/built").is_file(), "the build output is writable");
    assert_eq!(se_env(&root, &["gate", "fast", "--json"]).0, 0, "and so is one that exists");
}

#[test]
fn test_SYR_023_gate_fast_refuses_a_build_output_through_a_symlink() {
    // Build output `build/out`, `.gitignore build/`, and `build` a symlink to
    // an outside directory holding `out/owner.txt`. A plain `se gate fast`
    // must be refused, naming the build output, before the sandbox creates
    // and binds anything behind the link. Fails now: the run is not refused,
    // so the gate's build step writes behind the link (or fails without
    // naming it).
    let root = project(SEMP_BUILD, &gate(Some("build/out")), "se/.results/\nse/.runs/\nbuild/\n");
    let (_guard, dir) = outside_project(true);
    symlink(&dir, root.join("build")).unwrap();
    let (code, text) = se_env(&root, &["gate", "fast", "--json"]);
    assert_ne!(code, 0, "`se gate fast` must refuse a build output that goes through a symlink");
    refused(&text, "build/out");
    untouched(&root, &dir, "build", "out");
}

#[test]
fn test_SYR_023_implementer_report_refuses_a_build_output_through_a_symlink() {
    // The writer report runs while `build` does not exist yet. The owner then
    // commits `build` as a symlink to an outside directory holding
    // `out/owner.txt` (`build/` in .gitignore does not ignore a link), so it
    // is in the tree the clean copy exports. The implementer report must be
    // refused, naming the build output, before the copy's build output is
    // removed. Fails now: owner.txt is deleted and the report is accepted.
    let root = project(SEMP_BUILD, &gate(Some("build/out")), "se/.results/\nse/.runs/\nbuild/\n");
    let a = json(&root, &["step", "--task", "TSK-001"]);
    assert_eq!(a["role"], "test-engineer", "{a}");
    write(&root, TPATH, TEST);
    let w = json(&root, &["report", a["run_id"].as_str().unwrap()]);
    assert_eq!(w["ok"], true, "a build output that does not exist yet is fine: {w}");
    let (_guard, dir) = outside_project(true);
    let _ = std::fs::remove_dir_all(root.join("build"));
    symlink(&dir, root.join("build")).unwrap();
    sh(&root, "git add build && git commit -qm link");
    let b = json(&root, &["step", "--task", "TSK-001"]);
    assert_eq!(b["role"], "implementer", "{b}");
    write(&root, "src/add.sh", GOOD);
    let head = out(&root, "git rev-parse HEAD");
    let r = json(&root, &["report", b["run_id"].as_str().unwrap()]);
    let text = r.to_string();
    untouched(&root, &dir, "build", "out");
    assert_ne!(r["ok"], true, "the implementer report must be refused: {r}");
    refused(&text, "build/out");
    assert_eq!(out(&root, "git rev-parse HEAD"), head, "nothing is committed behind the refusal");
}

#[test]
fn test_SYR_023_gate_fast_refuses_a_symlinked_single_component_target() {
    // The default build output `target`, itself a symlink to an outside
    // directory holding `owner.txt`: refused likewise, naming `target`, with
    // nothing behind the link deleted, created or written. Fails now: the run
    // is not refused, so the gate's build step writes behind the link (or
    // fails without naming it).
    let root = project(SEMP, &gate(Some("target")), "se/.results/\nse/.runs/\ntarget/\n");
    let (_guard, dir) = outside_project(false);
    symlink(&dir, root.join("target")).unwrap();
    let (code, text) = se_env(&root, &["gate", "fast", "--json"]);
    assert_ne!(code, 0, "`se gate fast` must refuse a symlinked single-component build output");
    refused(&text, "target");
    untouched(&root, &dir, "target", "");
}

fn tasks(red_base: &str) -> String {
    format!("# Tasks\n\n## TSK-001 Add\nsee: STR-001\nstatus: todo\nowns: src/add.sh\nred-base: {red_base}\n")
}

/// A git fixture like red_base.rs's: the skeleton and `base_files` are
/// committed (that commit is the red base), the product code ships in the next
/// commit, and the task, written last, names the red base. `target/` is not
/// ignored, so a marker under it is tracked and unignored and reaches any
/// exported copy that does not remove the build output.
fn shipped(base_files: &[(&str, &str)], ship_files: &[(&str, &str)]) -> (common::TempProject, String) {
    let root = common::TempProject::new();
    let g = gate(None);
    let mut files: Vec<(&str, &str)> = vec![
        ("se/project-plan.md", SEMP),
        ("se/requirements.md", ITEMS),
        ("se/gate", g.as_str()),
        ("lint.conf", "strict\n"),
        (".gitignore", "se/.results/\nse/.runs/\n"),
    ];
    files.extend_from_slice(base_files);
    for (p, s) in &files {
        write(&root, p, s);
    }
    sh(
        &root,
        "chmod +x se/gate && git init -q && git config user.name t && git config user.email t@t && git add -A && git commit -qm base",
    );
    let base = out(&root, "git rev-parse HEAD");
    for (p, s) in ship_files {
        write(&root, p, s);
    }
    sh(&root, "git add -A && git commit -qm ship");
    write(&root, "se/tasks.md", &tasks(&base));
    sh(&root, "git add -A && git commit -qm task");
    (root, base)
}

/// Starts the writer session, writes the test and reports it.
fn writer_report(root: &Path, test: &str) -> Value {
    let a = json(root, &["step", "--task", "TSK-001"]);
    assert_eq!(a["role"], "test-engineer", "{a}");
    write(root, TPATH, test);
    json(root, &["report", a["run_id"].as_str().unwrap()])
}

#[test]
fn test_SYR_027_red_base_target_fail_marker_cannot_make_a_test_red() {
    // The add code already worked at the base, so a tracked, unignored
    // `target/fail` marker is the only thing that can make the test fail
    // there. The red-base copy must not carry the build output, so the marker
    // cannot lend the test its redness: the report is not accepted because of
    // it. Fails now: the marker reaches the red copy and the report is
    // accepted.
    let (root, _base) = shipped(&[("src/add.sh", GOOD_OLDER), ("target/fail", "poison\n")], &[("src/add.sh", GOOD)]);
    assert_eq!(out(&root, "git ls-files -- target"), "target/fail", "fixture: the marker is tracked and unignored");
    let head = out(&root, "git rev-parse HEAD");
    let r = writer_report(&root, &format!("[ ! -e target/fail ] && {TEST}"));
    let text = r.to_string();
    assert_ne!(
        r["ok"], true,
        "a test that is red at the base only through a build-output marker is not a red test: {r}"
    );
    assert!(text.contains("STR-001"), "the refusal must name the item: {r}");
    assert!(text.contains("do not fail at red-base"), "the refusal is the red check against the base: {r}");
    assert_ne!(r["phase"], "implementer", "the task stays with the writer: {r}");
    let st = state(&root, "TSK-001");
    assert!(st["locked"].as_object().is_none_or(|m| m.is_empty()), "no test is locked: {st}");
    assert_eq!(out(&root, "git rev-parse HEAD"), head, "nothing is committed");
    assert!(root.join("target/fail").is_file(), "the marker itself is not removed from the project");
}

#[test]
fn test_SYR_027_red_base_target_pass_marker_cannot_make_a_test_green() {
    // A tracked, unignored `target/pass` marker would make the test pass at
    // the base if it reached the red copy. With the build output removed from
    // that copy the test fails there for the right reason and passes now, so
    // the report is not refused because of it. Fails now: the marker reaches
    // the red copy and the report is refused.
    let (root, _base) = shipped(&[("src/add.sh", BAD), ("target/pass", "poison\n")], &[("src/add.sh", GOOD)]);
    assert_eq!(out(&root, "git ls-files -- target"), "target/pass", "fixture: the marker is tracked and unignored");
    let r = writer_report(&root, &format!("[ -e target/pass ] || {TEST}"));
    assert_eq!(r["ok"], true, "the marker must not make the test pass at the red base: {r}");
    assert_eq!(r["phase"], "implementer", "the task moves past the writer: {r}");
    let st = state(&root, "TSK-001");
    let h = blob(&root, TPATH);
    assert_eq!(st["locked"][TPATH].as_str(), Some(h.as_str()), "the accepted test is locked at its content: {st}");
    assert!(out(&root, "git log --all --format= --name-only").contains(TPATH), "the accepted test is committed: {r}");
    assert!(root.join("target/pass").is_file(), "the marker itself is not removed from the project");
}
