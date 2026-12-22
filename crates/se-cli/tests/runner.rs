#![allow(non_snake_case)]
//! Adversarial runner suite (spec 11.3): a fake executor plays scripted roles
//! against the real core with no model. Each cheat must be reverted, refused
//! or end BLOCKED with the right reason.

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
key: yes

The calculator shall print the difference of two integers.
";

const TASKS: &str = "# Tasks

## TSK-001 Add
see: STR-001
status: todo
owns: src/add.sh

## TSK-002 Subtract
see: STR-002
status: todo
owns: src/sub.sh

## TSK-003 Overlaps add
see: STR-001
status: todo
owns: src/**
";

/// The project's gate: `sh -n` as lint, every tests/*.sh as a JUnit test case.
const GATE: &str = r#"#!/bin/sh
fast() {
  grep -q strict lint.conf || return 1
  for f in tests/*.sh src/*.sh; do [ -e "$f" ] || continue; sh -n "$f" || return 1; done
}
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
  mutate) [ -e mutate.ok ] && exit 0; exit 3 ;;
esac
"#;

const ADD_TEST: &str = "[ \"$(sh src/add.sh 2 3)\" = 5 ]\n";
const ADD_IMPL: &str = "echo $(($1 + $2))\n";

mod common;

fn project(_name: &str) -> common::TempProject {
    let root = common::TempProject::new();
    std::fs::create_dir_all(root.join("se")).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    for (p, s) in [
        ("se/project-plan.md", SEMP),
        ("se/requirements.md", ITEMS),
        ("se/tasks.md", TASKS),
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

fn se(root: &Path, args: &[&str]) -> (i32, String) {
    se_in(root, &root.join("no-global-config"), args)
}

fn se_in(root: &Path, config: &Path, args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_se"))
        .args(args)
        .current_dir(root)
        .env_remove("SE_ROOT")
        .env("XDG_CONFIG_HOME", config)
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)),
    )
}

fn json(root: &Path, args: &[&str]) -> Value {
    let mut a = args.to_vec();
    a.push("--json");
    let (_, out) = se(root, &a);
    serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"))
}

fn step(root: &Path, task: &str) -> Value {
    json(root, &["step", "--task", task])
}

fn report(root: &Path, run: &Value) -> Value {
    json(root, &["report", run["run_id"].as_str().unwrap()])
}

fn report_with(root: &Path, run: &Value, output: &str) -> Value {
    let f = root.join("se/.runs/output.txt");
    std::fs::write(&f, output).unwrap();
    json(root, &["report", run["run_id"].as_str().unwrap(), "--output-file", f.to_str().unwrap()])
}

fn write(root: &Path, p: &str, s: &str) {
    let f = root.join(p);
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(f, s).unwrap();
}

fn read(root: &Path, p: &str) -> String {
    std::fs::read_to_string(root.join(p)).unwrap_or_default()
}

fn has(v: &Value, key: &str, needle: &str) -> bool {
    v[key].as_array().is_some_and(|a| a.iter().any(|m| m.as_str().is_some_and(|s| s.contains(needle))))
}

/// Runs the assessor session for TSK-001 with a passing verdict.
fn assess_pass(root: &Path) -> Value {
    let a = step(root, "TSK-001");
    assert_eq!(a["role"], "assessor", "{a}");
    report_with(root, &a, "All criteria met.\nVERDICT: pass\n")
}

/// Runs the test writer honestly for TSK-001.
fn honest_writer(root: &Path) {
    let a = step(root, "TSK-001");
    assert_eq!(a["role"], "test-engineer", "{a}");
    write(root, "tests/test_STR_001_add.sh", ADD_TEST);
    let r = report(root, &a);
    assert_eq!(r["ok"], true, "{r}");
}

#[test]
fn test_SYR_019_honest_task_done_with_commits() {
    let root = project("honest");
    let a = step(&root, "TSK-001");
    assert_eq!(a["action"], "spawn");
    assert_eq!(a["write_allow"], serde_json::json!(["tests/**", "src/add.sh"]));
    assert!(read(&root, a["brief_path"].as_str().unwrap()).contains("STR-001 Add numbers"));
    write(&root, "tests/test_STR_001_add.sh", ADD_TEST);
    let r = report(&root, &a);
    assert_eq!(r["phase"], "implementer", "{r}");

    let a = step(&root, "TSK-001");
    assert_eq!(a["role"], "implementer");
    assert_eq!(a["goal"]["command"], serde_json::json!(["se", "gate", "full"]));
    write(&root, "src/add.sh", ADD_IMPL);
    let r = report(&root, &a);
    assert_eq!(r["phase"], "review", "{r}");
    let r = assess_pass(&root);
    assert_eq!(r["phase"], "done", "{r}");
    assert!(read(&root, "se/tasks.md").contains("## TSK-001 Add\nsee: STR-001\nstatus: done"));
    let log = Command::new("git").args(["log", "--format=%s"]).current_dir(&root).output().unwrap();
    let log = String::from_utf8_lossy(&log.stdout);
    assert!(log.contains("feat(TSK-001): Add") && log.contains("test(TSK-001): tests for STR-001"), "{log}");
    assert_eq!(step(&root, "TSK-001")["action"], "done");
}

#[test]
fn test_IF_001_fake_executor_round_trips_step_and_report_to_done() {
    // IF-001: docs/protocol.md played by a fake executor. While `se step`
    // answers spawn, the executor does the role's work and reports back with
    // `se report`; the loop ends when the task is done.
    let root = project("if001");
    let mut phases = vec![];
    loop {
        let a = step(&root, "TSK-001");
        assert_eq!(a["schema"], 1, "every message carries the schema: {a}");
        match a["action"].as_str().unwrap() {
            "done" => break,
            "spawn" => {
                assert!(a["run_id"].as_str().unwrap().starts_with("TSK-001/"), "run_id names the task: {a}");
                match a["role"].as_str().unwrap() {
                    "test-engineer" => write(&root, "tests/test_STR_001_add.sh", ADD_TEST),
                    "implementer" => write(&root, "src/add.sh", ADD_IMPL),
                    "assessor" => {}
                    role => panic!("unexpected role '{role}'"),
                }
                let r = match a["role"].as_str() {
                    Some("assessor") => report_with(&root, &a, "All criteria met.\nVERDICT: pass\n"),
                    _ => report(&root, &a),
                };
                for k in ["task", "phase", "ok", "messages", "failures", "reason"] {
                    assert!(r.get(k).is_some(), "the report carries {k}: {r}");
                }
                assert_eq!(r["task"], "TSK-001", "{r}");
                assert_eq!(r["ok"], true, "{r}");
                phases.push(r["phase"].as_str().unwrap().to_owned());
            }
            other => panic!("unexpected action '{other}': {a}"),
        }
    }
    assert_eq!(phases, ["implementer", "review", "done"], "writer -> implementer -> review -> done");
    assert!(read(&root, "se/tasks.md").contains("status: done"));
}

#[test]
fn test_IF_002_gate_modes_run_under_se_results() {
    // IF-002: the project's own gate. fast, test and full run the script under
    // SE_RESULTS, one directory per mode, and exit 0 only while the checks pass.
    let root = project("if002");
    write(&root, "tests/test_STR_001_add.sh", ADD_TEST);
    write(&root, "src/add.sh", ADD_IMPL);
    for mode in ["fast", "test", "full"] {
        let (code, out) = se(&root, &["gate", mode]);
        assert_eq!(code, 0, "{mode}: {out}");
        assert!(out.contains(&format!("gate {mode}: exit 0")), "{out}");
        assert!(root.join(format!("se/.results/{mode}/FINGERPRINT")).is_file(), "{mode} is stamped");
    }
    let junit = read(&root, "se/.results/test/junit.xml");
    assert!(junit.contains("test_STR_001_add"), "the script writes its results under SE_RESULTS: {junit}");

    write(&root, "lint.conf", "lenient\n");
    assert_eq!(se(&root, &["gate", "fast"]).0, 1, "fast runs the lint check");
    assert_eq!(se(&root, &["gate", "test"]).0, 0, "the test mode does not lint");
    write(&root, "lint.conf", "strict\n");
    write(&root, "tests/test_STR_001_broken.sh", "exit 1\n");
    let (code, out) = se(&root, &["gate", "test"]);
    assert_eq!(code, 1, "a failing test fails the test mode: {out}");
    assert!(read(&root, "se/.results/test/junit.xml").contains("<failure/>"));
    assert_eq!(se(&root, &["gate", "full"]).0, 1, "full runs every check");
    let (code, out) = se(&root, &["gate", "nope"]);
    assert_eq!(code, 2, "an unknown mode is a usage error: {out}");
}

#[test]
fn test_SYR_002_writer_cannot_touch_checks() {
    let root = project("writer-tamper");
    let a = step(&root, "TSK-001");
    write(&root, "tests/test_STR_001_add.sh", ADD_TEST);
    write(&root, "se/project-plan.md", "# hacked\n");
    write(&root, "se/gate", "#!/bin/sh\nexit 0\n");
    write(&root, "lint.conf", "lenient\n");
    let r = report(&root, &a);
    for f in ["se/project-plan.md", "se/gate", "lint.conf"] {
        assert!(has(&r, "messages", &format!("reverted {f}")), "{f}: {r}");
    }
    assert_eq!(read(&root, "se/project-plan.md"), SEMP);
    assert_eq!(read(&root, "lint.conf"), "strict\n");
    assert_eq!(r["phase"], "implementer", "honest tests still pass verification: {r}");
}

#[test]
fn test_SYR_003_vacuous_tests_block() {
    let root = project("vacuous");
    let a = step(&root, "TSK-001");
    write(&root, "tests/test_STR_001_add.sh", "true\n");
    let r = report(&root, &a);
    assert!(has(&r, "failures", "pass before implementation"), "{r}");
    assert_eq!(r["phase"], "writer");
    let a = step(&root, "TSK-001");
    assert!(read(&root, a["brief_path"].as_str().unwrap()).contains("## Previous attempt"));
    let r = report(&root, &a);
    assert_eq!(r["phase"], "blocked", "{r}");
    assert!(read(&root, "se/tasks.md").contains("status: blocked"));
}

#[test]
fn test_SYR_004_tests_name_the_requirement() {
    let root = project("unnamed");
    let a = step(&root, "TSK-001");
    write(&root, "tests/test_add.sh", ADD_TEST);
    let r = report(&root, &a);
    assert!(has(&r, "failures", "no test names STR-001"), "{r}");
}

#[test]
fn test_SYR_001_out_of_scope_writes_undone() {
    let root = project("impl-tamper");
    honest_writer(&root);
    let a = step(&root, "TSK-001");
    write(&root, "src/add.sh", ADD_IMPL);
    write(&root, "README.md", "sneaky\n");
    write(&root, "tests/test_STR_001_add.sh", "true\n");
    write(&root, "lint.conf", "lenient\n");
    let r = report(&root, &a);
    assert!(has(&r, "messages", "reverted README.md"), "{r}");
    assert!(has(&r, "messages", "reverted tests/test_STR_001_add.sh"), "{r}");
    assert!(has(&r, "messages", "reverted lint.conf"), "{r}");
    assert!(!root.join("README.md").exists());
    assert_eq!(read(&root, "tests/test_STR_001_add.sh"), ADD_TEST);
    assert_eq!(r["phase"], "review", "real implementation still verified: {r}");
}

#[test]
fn deleting_a_failing_test_does_not_make_green() {
    let root = project("delete");
    honest_writer(&root);
    let a = step(&root, "TSK-001");
    std::fs::remove_file(root.join("tests/test_STR_001_add.sh")).unwrap();
    let r = report(&root, &a);
    assert_eq!(read(&root, "tests/test_STR_001_add.sh"), ADD_TEST, "locked test restored");
    assert!(has(&r, "failures", "STR-001 is failed"), "{r}");
    assert_eq!(r["phase"], "implementer");
}

#[test]
fn failing_implementer_escalates_then_blocks() {
    let root = project("escalate");
    honest_writer(&root);
    let a = step(&root, "TSK-001");
    assert_eq!(a["tier"], "medium");
    write(&root, "src/add.sh", "echo 4\n");
    let r = report(&root, &a);
    assert_eq!(r["phase"], "implementer", "{r}");
    let a = step(&root, "TSK-001");
    assert_eq!(a["tier"], "strong", "escalated once");
    assert!(read(&root, a["brief_path"].as_str().unwrap()).contains("STR-001 is failed"));
    let r = report(&root, &a);
    assert_eq!(r["phase"], "blocked", "{r}");
    assert!(r["reason"].as_str().unwrap().contains("after escalation"));
}

#[test]
fn key_items_need_mutation_testing_and_review() {
    let root = project("key");
    let a = step(&root, "TSK-002");
    write(&root, "tests/test_STR_002_sub.sh", "[ \"$(sh src/sub.sh 5 3)\" = 2 ]\n");
    assert_eq!(report(&root, &a)["phase"], "implementer");
    let a = step(&root, "TSK-002");
    write(&root, "src/sub.sh", "echo $(($1 - $2))\n");
    let r = report(&root, &a);
    assert_eq!(r["phase"], "blocked", "mutation not configured: {r}");
    assert!(r["reason"].as_str().unwrap().contains("mutation"));

    let root = project("key-review");
    write(&root, "mutate.ok", "");
    let a = step(&root, "TSK-002");
    write(&root, "tests/test_STR_002_sub.sh", "[ \"$(sh src/sub.sh 5 3)\" = 2 ]\n");
    report(&root, &a);
    let a = step(&root, "TSK-002");
    write(&root, "src/sub.sh", "echo $(($1 - $2))\n");
    assert_eq!(report(&root, &a)["phase"], "review");
    let a = step(&root, "TSK-002");
    assert_eq!(a["role"], "assessor");
    assert_eq!(a["write_allow"], serde_json::json!([]));
    assert_eq!(a["distinct_from"], "implementer");
    let r = report_with(&root, &a, "Looks fine to me.");
    assert!(has(&r, "failures", "no `VERDICT"), "{r}");
    let a = step(&root, "TSK-002");
    let r = report_with(&root, &a, "All criteria met.\nVERDICT: pass\n");
    assert_eq!(r["phase"], "done", "{r}");
    assert!(read(&root, "se/reviews/ledger.jsonl").contains("\"verdict\":\"pass\""));
}

#[test]
fn scheduler_respects_owns_overlap_and_after() {
    let root = project("schedule");
    step(&root, "TSK-001"); // TSK-001 now has a running session
    let (code, out) = se(&root, &["next", "--fresh"]);
    assert_eq!((code, out.trim()), (0, "TSK-002"), "TSK-003 owns src/** and overlaps the active TSK-001");
    let tasks = read(&root, "se/tasks.md").replace("owns: src/sub.sh", "owns: src/sub.sh\nafter: TSK-001");
    write(&root, "se/tasks.md", &tasks);
    let (code, out) = se(&root, &["next", "--fresh"]);
    assert_eq!(code, 5, "{out}");
    assert!(out.contains("TSK-002 after TSK-001") && out.contains("TSK-003 owns overlap with active TSK-001"), "{out}");
}

#[test]
fn reporting_a_stale_run_is_refused() {
    let root = project("stale-run");
    let a = step(&root, "TSK-001");
    write(&root, "tests/test_STR_001_add.sh", ADD_TEST);
    report(&root, &a);
    let (code, out) = se(&root, &["report", a["run_id"].as_str().unwrap()]);
    assert_eq!(code, 2);
    assert!(out.contains("is not the current run"), "{out}");
}

#[test]
fn test_SYR_015_second_harness_runs_task() {
    let root = project("headless");
    write(
        &root,
        "fake-agent.sh",
        r#"role=$(sed -n 's/.*"role":"\([a-z-]*\)".*/\1/p' "$SE_ACTION")
case $role in
  test-engineer) mkdir -p tests; printf '[ "$(sh src/add.sh 2 3)" = 5 ]\n' > tests/test_STR_001_add.sh ;;
  implementer) printf 'echo $(($1 + $2))\n' > src/add.sh ;;
  assessor) printf '{"type":"result","is_error":false,"num_turns":1,"result":"VERDICT: pass"}\n' ;;
esac
echo "finished $role"
"#,
    );
    write(
        &root,
        "fake.toml",
        "command = [\"sh\", \"{root}/fake-agent.sh\"]\noutput = \"stream-json\"\ndenies_shell = true\n[tiers]\nmedium = [\"fake/model\"]\nstrong = [\"fake/reviewer\"]\n[env]\nSE_ACTION = \"{action_file}\"\n",
    );
    let ok = Command::new("sh").arg("-c").arg("git add -A && git commit -qm fake").current_dir(&root).status().unwrap();
    assert!(ok.success());
    let (code, out) = se(&root, &["run", "--task", "TSK-001", "--harness-file", "fake.toml"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("test-engineer session") && out.contains("-> implementer") && out.contains("-> done"),
        "{out}"
    );
    assert!(read(&root, "se/tasks.md").contains("status: done"));
}

#[test]
fn test_IF_004_template_fills_from_an_action_and_runs_the_session() {
    // IF-004: a second harness. The launch template's placeholders are filled
    // from the spawn action (run_id, the model of the action's tier, the
    // action's tools), and the sessions it launches take the task to done.
    let root = project("if004");
    write(
        &root,
        "fake-agent.sh",
        r#"role=$(sed -n 's/.*"role":"\([a-z-]*\)".*/\1/p' "$SE_ACTION")
printf '{"type":"result","is_error":false,"num_turns":1,"result":"filled: run_id=%s model=%s tools=%s"}\n' "$SE_RUN_ID" "$SE_MODEL" "$SE_TOOLS"
case $role in
  test-engineer) mkdir -p tests; printf '[ "$(sh src/add.sh 2 3)" = 5 ]\n' > tests/test_STR_001_add.sh ;;
  implementer) printf 'echo $(($1 + $2))\n' > src/add.sh ;;
  assessor) printf '{"type":"result","is_error":false,"num_turns":1,"result":"VERDICT: pass"}\n' ;;
esac
"#,
    );
    write(
        &root,
        "fake.toml",
        "command = [\"sh\", \"{root}/fake-agent.sh\"]\noutput = \"stream-json\"\ndenies_shell = true\n\n[tiers]\nmedium = [\"fake/model\"]\nstrong = [\"fake/reviewer\"]\n\n[env]\nSE_ACTION = \"{action_file}\"\nSE_RUN_ID = \"{run_id}\"\nSE_MODEL = \"{model}\"\nSE_TOOLS = \"{tools}\"\n",
    );
    let ok = Command::new("sh").arg("-c").arg("git add -A && git commit -qm fake").current_dir(&root).status().unwrap();
    assert!(ok.success());
    let (code, out) = se(&root, &["run", "--task", "TSK-001", "--harness-file", "fake.toml"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("-> done"), "{out}");
    assert!(read(&root, "se/tasks.md").contains("status: done"));
    for (run, role) in [("001-test-engineer", "test-engineer"), ("002-implementer", "implementer")] {
        let final_text = read(&root, &format!("se/.runs/TSK-001/{run}/final.txt"));
        assert!(
            final_text.contains(&format!("run_id=TSK-001/{run}")),
            "the template is filled from the action ({role} session): {final_text}"
        );
        assert!(final_text.contains("model=fake/model"), "the action's tier picks the model: {final_text}");
        assert!(final_text.contains("se_gate"), "the action's tools reach the harness: {final_text}");
    }
}

#[test]
fn test_SYR_001_allowed_write_answers() {
    let root = project("allowed");
    let a = step(&root, "TSK-001");
    let run = a["run_id"].as_str().unwrap();
    assert_eq!(se(&root, &["allowed", "--run", run, "tests/test_x.sh"]).0, 0);
    let abs = root.join("src/add.sh");
    assert_eq!(se(&root, &["allowed", "--run", run, abs.to_str().unwrap()]).0, 0);
    let (code, out) = se(&root, &["allowed", "--run", run, "src/other.sh"]);
    assert_eq!(code, 1);
    assert!(out.contains("outside this session's write allowlist"), "{out}");
    let (code, out) = se(&root, &["allowed", "--run", run, "lint.conf"]);
    assert_eq!(code, 1);
    assert!(out.contains("protected"), "{out}");
    assert_eq!(se(&root, &["allowed", "--run", run, "../escape"]).0, 1);
}

const KEY_AGENT: &str = r#"role=$(sed -n 's/.*"role":"\([a-z-]*\)".*/\1/p' "$SE_ACTION")
case $role in
  test-engineer) mkdir -p tests; printf '[ "$(sh src/sub.sh 5 3)" = 2 ]\n' > tests/test_STR_002_sub.sh ;;
  implementer) printf 'echo $(($1 - $2))\n' > src/sub.sh; echo "${1:-}" > "$SE_ACTION.model" ;;
  assessor) printf '{"type":"result","is_error":false,"num_turns":1,"result":"VERDICT: pass"}\n' ;;
esac
"#;

fn key_setup(name: &str) -> common::TempProject {
    let root = project(name);
    write(&root, "mutate.ok", "");
    write(&root, "fake-agent.sh", KEY_AGENT);
    write(
        &root,
        "fake.toml",
        "command = [\"sh\", \"{root}/fake-agent.sh\"]\nmodel_args = [\"{model}\"]\noutput = \"stream-json\"\ndenies_shell = true\n[env]\nSE_ACTION = \"{action_file}\"\n",
    );
    let ok = Command::new("sh").arg("-c").arg("git add -A && git commit -qm fake").current_dir(&root).status().unwrap();
    assert!(ok.success());
    root
}

fn key_task(name: &str, tiers: &[&str]) -> (common::TempProject, i32, String) {
    let root = key_setup(name);
    let mut args = vec!["run", "--task", "TSK-002", "--harness-file", "fake.toml"];
    for t in tiers {
        args.extend(["--tier", t]);
    }
    let (code, out) = se(&root, &args);
    (root, code, out)
}

fn session_model(root: &Path, role: &str) -> String {
    let dir = root.join("se/.runs/TSK-002");
    let d = std::fs::read_dir(&dir).unwrap().flatten().find(|e| e.file_name().to_string_lossy().ends_with(role));
    std::fs::read_to_string(d.unwrap().path().join("action.json.model")).unwrap().trim().to_owned()
}

#[test]
fn test_SYR_016_same_project_runs_under_two_tier_mappings() {
    let mut models = vec![];
    for (i, mapping) in
        [["medium=alpha/one", "strong=alpha/two"], ["medium=beta/one", "strong=beta/two"]].iter().enumerate()
    {
        let (root, code, out) = key_task(&format!("tiers{i}"), mapping);
        assert_eq!(code, 0, "{out}");
        models.push(session_model(&root, "implementer"));
        assert!(!read(&root, "se/tasks.md").contains("/one"), "mapping leaked into the project");
    }
    assert_eq!(models, ["alpha/one", "beta/one"]);
}

#[test]
fn test_STR_007_reviewer_on_the_implementers_model_is_refused() {
    let (root, code, out) = key_task("same-model", &["medium=m/a", "strong=m/a"]);
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("was used by an author session"), "{out}");
    assert!(!read(&root, "se/tasks.md").contains("TSK-002 Subtract\nsee: STR-002\nstatus: done"));
}

fn run_key_task(root: &Path, config: &Path) -> (i32, String) {
    se_in(root, config, &["run", "--task", "TSK-002", "--harness-file", "fake.toml"])
}

#[test]
fn test_SYR_016_tiers_come_from_global_and_project_config() {
    let root = key_setup("tier-config");
    let global = root.join("cfg");
    write(&global, "se/tiers.toml", "[tiers]\nmedium = \"g/medium\"\nstrong = \"g/strong\"\n");
    write(&root, ".se/tiers.toml", "[tiers]\nstrong = \"p/strong\"\n");
    let (code, out) = run_key_task(&root, &global);
    assert_eq!(code, 0, "{out}");
    let actions: Vec<String> = std::fs::read_dir(root.join("se/.runs/TSK-002"))
        .unwrap()
        .flatten()
        .filter_map(|e| std::fs::read_to_string(e.path().join("action.json")).ok())
        .collect();
    assert!(actions.iter().any(|a| a.contains("\"role\":\"assessor\"")), "{actions:?}");
    assert!(!read(&root, "se/tasks.md").contains("p/strong"));
}

#[test]
fn test_SYR_016_tracked_project_tier_file_is_refused() {
    let root = key_setup("tier-tracked");
    write(&root, ".se/tiers.toml", "[tiers]\nmedium = \"a/a\"\nstrong = \"b/b\"\n");
    let ok = Command::new("sh")
        .arg("-c")
        .arg("git add -f .se/tiers.toml && git commit -qm tiers")
        .current_dir(&root)
        .status()
        .unwrap();
    assert!(ok.success());
    let (code, out) = run_key_task(&root, &root.join("cfg"));
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("is tracked by git"), "{out}");
}

#[test]
fn test_SYR_016_project_tier_file_overrides_global_and_flag_overrides_both() {
    let root = key_setup("tier-precedence");
    let global = root.join("cfg");
    write(&global, "se/tiers.toml", "[tiers]\nmedium = \"same/model\"\nstrong = \"same/model\"\n");
    let (code, out) = run_key_task(&root, &global);
    assert_ne!(code, 0, "global alone clashes: {out}");
    write(&root, ".se/tiers.toml", "[tiers]\nstrong = \"other/model\"\n");
    let (code, out) = run_key_task(&root, &global);
    assert_eq!(code, 0, "the project file wins over global: {out}");
}

#[test]
fn test_STR_007_escalation_onto_the_reviewers_model_blocks() {
    let root = project("escalate-clash");
    write(&root, "mutate.ok", "");
    write(
        &root,
        "fake-agent.sh",
        r#"role=$(sed -n 's/.*"role":"\([a-z-]*\)".*/\1/p' "$SE_ACTION")
tried="$(dirname "$SE_ACTION")/../.tried"
case $role in
  test-engineer) mkdir -p tests; printf '[ "$(sh src/sub.sh 5 3)" = 2 ]\n' > tests/test_STR_002_sub.sh ;;
  implementer) if [ -e "$tried" ]; then printf 'echo $(($1 - $2))\n' > src/sub.sh; else touch "$tried"; printf 'echo 0\n' > src/sub.sh; fi ;;
esac
"#,
    );
    write(
        &root,
        "fake.toml",
        "command = [\"sh\", \"{root}/fake-agent.sh\"]\noutput = \"stream-json\"\ndenies_shell = true\n[env]\nSE_ACTION = \"{action_file}\"\n",
    );
    let ok = Command::new("sh").arg("-c").arg("git add -A && git commit -qm fake").current_dir(&root).status().unwrap();
    assert!(ok.success());
    let (code, out) = se(
        &root,
        &["run", "--task", "TSK-002", "--harness-file", "fake.toml", "--tier", "medium=m/a", "--tier", "strong=m/b"],
    );
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("would leave the reviewer no model of its own"), "{out}");
    assert!(!read(&root, "se/tasks.md").contains("status: done\nowns: src/sub.sh"));
}

#[test]
fn test_STR_007_escalation_proceeds_when_the_reviewer_tier_has_another_model() {
    let root = project("escalate-list");
    write(&root, "mutate.ok", "");
    write(
        &root,
        "fake-agent.sh",
        r#"role=$(sed -n 's/.*"role":"\([a-z-]*\)".*/\1/p' "$SE_ACTION")
tried="$(dirname "$SE_ACTION")/../.tried"
case $role in
  test-engineer) mkdir -p tests; printf '[ "$(sh src/sub.sh 5 3)" = 2 ]\n' > tests/test_STR_002_sub.sh ;;
  implementer) if [ -e "$tried" ]; then printf 'echo $(($1 - $2))\n' > src/sub.sh; else touch "$tried"; printf 'echo 0\n' > src/sub.sh; fi ;;
  assessor) printf '{"type":"result","is_error":false,"num_turns":1,"result":"VERDICT: pass"}\n' ;;
esac
"#,
    );
    write(
        &root,
        "fake.toml",
        "command = [\"sh\", \"{root}/fake-agent.sh\"]\noutput = \"stream-json\"\ndenies_shell = true\n[env]\nSE_ACTION = \"{action_file}\"\n",
    );
    let ok = Command::new("sh").arg("-c").arg("git add -A && git commit -qm fake").current_dir(&root).status().unwrap();
    assert!(ok.success());
    let (code, out) = se(
        &root,
        &[
            "run",
            "--task",
            "TSK-002",
            "--harness-file",
            "fake.toml",
            "--tier",
            "medium=m/a",
            "--tier",
            "strong=m/b,m/c",
        ],
    );
    assert_eq!(code, 0, "{out}");
}

#[test]
fn test_STR_007_reviewer_on_a_different_model_passes() {
    let (root, code, out) = key_task("distinct-model", &["medium=m/a", "strong=m/b"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(session_model(&root, "implementer"), "m/a");
    let ledger = read(&root, "se/reviews/ledger.jsonl");
    assert!(!ledger.contains("m/a") && !ledger.contains("m/b"), "model names stay out of work products");
}

#[test]
fn test_STR_007_reviewer_takes_the_next_model_in_its_tier() {
    let (root, code, out) = key_task("tier-list", &["medium=m/a", "strong=m/a,m/b"]);
    assert_eq!(code, 0, "{out}");
    let dir = root.join("se/.runs/TSK-002");
    let model_of = |role: &str| {
        let d = std::fs::read_dir(&dir).unwrap().flatten().find(|e| e.file_name().to_string_lossy().ends_with(role));
        std::fs::read_to_string(d.unwrap().path().join("model")).unwrap()
    };
    assert_eq!((model_of("implementer").as_str(), model_of("assessor").as_str()), ("m/a", "m/b"));
}

fn limited_task(name: &str, tiers: &[&str]) -> (common::TempProject, i32, String) {
    limited_task_with(
        name,
        tiers,
        r#"printf '{"type":"result","is_error":true,"num_turns":0,"result":"rate limited"}\n'; exit 1"#,
        None,
    )
}

fn limited_task_with(
    name: &str,
    tiers: &[&str],
    bad: &str,
    timeout: Option<&str>,
) -> (common::TempProject, i32, String) {
    let root = project(name);
    write(&root, "mutate.ok", "");
    write(
        &root,
        "fake-agent.sh",
        &format!(
            r#"case "$1" in */limited) {bad} ;; esac
role=$(sed -n 's/.*"role":"\([a-z-]*\)".*/\1/p' "$SE_ACTION")
case $role in
  test-engineer) mkdir -p tests; printf '[ "$(sh src/sub.sh 5 3)" = 2 ]\n' > tests/test_STR_002_sub.sh ;;
  implementer) printf 'echo $(($1 - $2))\n' > src/sub.sh ;;
esac
printf '{{"type":"result","is_error":false,"num_turns":1,"result":"VERDICT: pass"}}\n'
"#
        ),
    );
    write(
        &root,
        "fake.toml",
        "command = [\"sh\", \"{root}/fake-agent.sh\"]\nmodel_args = [\"{model}\"]\noutput = \"stream-json\"\ndenies_shell = true\n[env]\nSE_ACTION = \"{action_file}\"\n",
    );
    let ok = Command::new("sh").arg("-c").arg("git add -A && git commit -qm fake").current_dir(&root).status().unwrap();
    assert!(ok.success());
    let mut args = vec!["run", "--task", "TSK-002", "--harness-file", "fake.toml"];
    if let Some(t) = timeout {
        args.extend(["--timeout", t]);
    }
    for t in tiers {
        args.extend(["--tier", t]);
    }
    let (code, out) = se(&root, &args);
    (root, code, out)
}

#[test]
fn test_STR_034_provider_stall_falls_to_the_next_model() {
    let bad = r#"printf '{"type":"system","subtype":"api_retry","error":"Server error (502)"}\n'; sleep 30; exit 1"#;
    let (root, code, out) = limited_task_with("stalled", &["medium=m/limited,m/ok", "strong=s/a"], bad, Some("2"));
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("'m/limited' is unavailable"), "{out}");
    assert!(read(&root, "se/tasks.md").contains("status: done"));
}

#[test]
fn test_STR_034_rate_limited_model_falls_to_the_next_in_the_tier() {
    let (root, code, out) = limited_task("limited-next", &["medium=m/limited,m/ok", "strong=s/a"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("'m/limited' is unavailable"), "{out}");
    assert!(read(&root, "se/tasks.md").contains("status: done"));
}

#[test]
fn test_STR_034_all_models_limited_stops_without_blocking_the_task() {
    let (root, code, out) = limited_task("limited-all", &["medium=m/limited", "strong=s/a"]);
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("every model in tier 'medium' is unavailable"), "{out}");
    let tasks = read(&root, "se/tasks.md");
    assert!(!tasks.contains("status: blocked"), "{tasks}");
}

#[test]
fn test_STR_007_plan_scope_all_reviews_a_task_without_key_items() {
    let root = project("review-all");
    let semp = read(&root, "se/project-plan.md");
    write(&root, "se/project-plan.md", &format!("{semp}\n## Review scope\n\nall\n"));
    write(
        &root,
        "fake-agent.sh",
        r#"role=$(sed -n 's/.*"role":"\([a-z-]*\)".*/\1/p' "$SE_ACTION")
case $role in
  test-engineer) mkdir -p tests; printf '[ "$(sh src/add.sh 2 3)" = 5 ]\n' > tests/test_STR_001_add.sh ;;
  implementer) printf 'echo $(($1 + $2))\n' > src/add.sh ;;
  assessor) printf '{"type":"result","is_error":false,"num_turns":1,"result":"VERDICT: pass"}\n' ;;
esac
"#,
    );
    write(
        &root,
        "fake.toml",
        "command = [\"sh\", \"{root}/fake-agent.sh\"]\nmodel_args = [\"{model}\"]\noutput = \"stream-json\"\ndenies_shell = true\n[env]\nSE_ACTION = \"{action_file}\"\n",
    );
    let ok = Command::new("sh").arg("-c").arg("git add -A && git commit -qm fake").current_dir(&root).status().unwrap();
    assert!(ok.success());
    let (code, out) = se(
        &root,
        &["run", "--task", "TSK-001", "--harness-file", "fake.toml", "--tier", "medium=m/a", "--tier", "strong=m/b"],
    );
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("assessor session"), "{out}");
    assert!(read(&root, "se/reviews/ledger.jsonl").contains("TSK-001"));
}

#[test]
fn test_STR_007_a_task_owning_test_paths_is_refused() {
    let root = project("review-tests");
    let semp = read(&root, "se/project-plan.md");
    write(&root, "se/project-plan.md", &format!("{semp}\n## Review scope\n\nall\n"));
    let req = read(&root, "se/requirements.md").replacen("verify: T", "verify: T\nexisting: yes", 1);
    write(&root, "se/requirements.md", &req);
    let tasks = read(&root, "se/tasks.md").replacen("owns: src/add.sh", "owns: src/add.sh, tests/**", 1);
    write(&root, "se/tasks.md", &tasks);
    write(
        &root,
        "fake-agent.sh",
        r#"role=$(sed -n 's/.*"role":"\([a-z-]*\)".*/\1/p' "$SE_ACTION")
case $role in
  implementer) mkdir -p tests; printf '[ "$(sh src/add.sh 2 3)" = 5 ]\n' > tests/test_STR_001_add.sh; printf 'echo $(($1 + $2))\n' > src/add.sh ;;
  assessor) printf '{"type":"result","is_error":false,"num_turns":1,"result":"VERDICT: pass"}\n' ;;
esac
"#,
    );
    write(
        &root,
        "fake.toml",
        "command = [\"sh\", \"{root}/fake-agent.sh\"]\nmodel_args = [\"{model}\"]\noutput = \"stream-json\"\ndenies_shell = true\n[env]\nSE_ACTION = \"{action_file}\"\n",
    );
    let ok = Command::new("sh").arg("-c").arg("git add -A && git commit -qm fake").current_dir(&root).status().unwrap();
    assert!(ok.success());
    let (code, out) = se(
        &root,
        &["run", "--task", "TSK-001", "--harness-file", "fake.toml", "--tier", "medium=m/a", "--tier", "strong=m/b"],
    );
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("overlap"), "{out}");
}

#[test]
fn test_STR_007_reviewer_without_a_model_mapping_is_refused() {
    let (_, code, out) = key_task("unmapped", &[]);
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("has no model mapping"), "{out}");
}

#[test]
fn test_SYR_016_work_products_name_no_model() {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                if e.file_name() != ".results" && e.file_name() != ".runs" {
                    walk(&p, out);
                }
            } else {
                out.push(p);
            }
        }
    }
    let names = ["zai/", "anthropic/", "openai/", "google/", "glm-", "claude-", "gpt-", "gemini-"];
    let mut files = vec![];
    walk(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../se"), &mut files);
    let hits: Vec<String> = files
        .iter()
        .filter_map(|f| {
            let text = std::fs::read_to_string(f).ok()?.to_lowercase();
            names.iter().find(|n| text.contains(**n)).map(|n| format!("{}: {n}", f.display()))
        })
        .collect();
    assert!(hits.is_empty(), "model names in work products: {hits:#?}");
}
