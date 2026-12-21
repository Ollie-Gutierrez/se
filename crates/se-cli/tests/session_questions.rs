#![allow(non_snake_case)]
//! Questions raised in a session are kept (TSK-031).
//!
//! A session asks questions with `se_ask`, which runs `se question add` and
//! writes `se/questions.md` — a file under `se/**`, which a session may not
//! write, so at `se report` the runner used to revert every change to it as
//! tampering and the question was lost. At report the runner now judges the
//! change to the file: it is kept when it only adds new questions (QST items)
//! and leaves every existing question and answer unchanged, so a question
//! added during a session survives the report and is listed afterwards. Any
//! other change to the file is reverted as tampering, as today: a session
//! cannot answer questions, so an answer it adds is reverted, and an edit to
//! an existing question is reverted. `se question list` never creates or
//! modifies `se/questions.md`.
//!
//! STR-032: a question raised in a child system waits on the owner while work
//! in other systems continues.
//!
//! TSK-032 (TRR 1 Q6): the questions commands take one line each, so a node
//! or text holding a newline or carriage return is rejected and writes
//! nothing — a forged `answer:` or `node:` line cannot ride along through
//! them — and the additions-only judgement fails closed when the old
//! questions file itself has parse issues, which a re-render would otherwise
//! hide a change behind. A question added onto a questions file the owner
//! already keeps is kept with the kept message, and a question or answer
//! deleted from it is reverted at the CLI level.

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

/// The `engine` child system of interest: its own `se/` tree holds SSR-001 and
/// TSK-002, so a session for TSK-002 works in the engine system.
const ENGINE_REQS: &str = "# Requirements

## SSR-001 Engine adds
from: STR-001
rationale: r
class: functional
verify: T
criteria: `engine add 2 3` prints 5.

The engine shall print the sum of two integers.
";

const ENGINE_TASKS: &str = "# Tasks

## TSK-002 Engine add
see: SSR-001
status: todo
owns: engine/src/engine.sh
";

/// The project's gate: `sh -n` as lint, every tests/*.sh as a JUnit test case.
const GATE: &str = r#"#!/bin/sh
fast() {
  grep -q strict lint.conf || return 1
  for f in tests/*.sh src/*.sh; do [ -e "$f" ] || continue; sh -n "$f" || return 1; done
}
tests() {
  out="$SE_RESULTS/junit.xml"; echo '<testsuite>' > "$out"; rc=0
  for f in tests/*.sh; do
    [ -e "$f" ] || continue; n=$(basename "$f" .sh)
    if sh "$f" >/dev/null 2>&1; then echo "<testcase name=\"$n\"/>" >> "$out"
    else echo "<testcase name=\"$n\"><failure/></testcase>" >> "$out"; rc=1; fi
  done
  echo '</testsuite>' >> "$out"; return $rc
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
const ENGINE_TEST: &str = "[ \"$(sh engine/src/engine.sh 2 3)\" = 5 ]\n";

/// A questions file the owner keeps: one open question in the root system.
const QUESTIONS: &str = "# Questions

## QST-1 What range of values?
node: root
";

/// The same file after a session rewords the question it holds.
const REWORDED: &str = "# Questions

## QST-1 Which export format, really?
node: engine
";

/// The same file once the owner has answered the question.
const ANSWERED: &str = "# Questions

## QST-1 What range of values?
node: root
answer: 0 to 9
";

/// A questions file with parse issues of its own: QST-1 carries a duplicate
/// `node:` line, which the parser reports and drops.
const MALFORMED: &str = "# Questions

## QST-1 What range of values?
node: root
node: engine
";

/// A git fixture project with TSK-001 open, plus any extra files (a questions
/// file the owner already keeps, or an `engine` child system of interest).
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

fn project(_name: &str, extra: &[(&str, &str)]) -> common::TempProject {
    let root = common::TempProject::new();
    let mut files: Vec<(&str, &str)> = vec![
        ("se/project-plan.md", SEMP),
        ("se/requirements.md", ITEMS),
        ("se/tasks.md", TASKS),
        ("se/gate", GATE),
        ("lint.conf", "strict\n"),
        (".gitignore", "se/.results/\nse/.runs/\n"),
    ];
    files.extend_from_slice(extra);
    for (p, s) in files {
        let f = root.join(p);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, s).unwrap();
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
        .env_remove("SE_CORPUS")
        .env("XDG_CONFIG_HOME", root.join("no-global-config"))
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)),
    )
}

fn se_ok(root: &Path, args: &[&str]) -> String {
    let (c, o) = se(root, args);
    assert_eq!(c, 0, "{args:?}: {o}");
    o
}

fn sh(root: &Path, cmd: &str) {
    let ok = Command::new("sh").arg("-c").arg(cmd).current_dir(root).status().unwrap();
    assert!(ok.success(), "{cmd}");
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

fn write(root: &Path, p: &str, s: &str) {
    let f = root.join(p);
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(&f, s).unwrap();
}

fn read(root: &Path, p: &str) -> String {
    std::fs::read_to_string(root.join(p)).unwrap_or_default()
}

fn has(v: &Value, key: &str, needle: &str) -> bool {
    v[key].as_array().is_some_and(|a| a.iter().any(|m| m.as_str().is_some_and(|s| s.contains(needle))))
}

/// A question the session raises through `se_ask`, which runs
/// `se question add`, survives the report and is listed afterwards.
#[test]
fn test_TSK_031_session_question_survives_report_and_is_listed() {
    let root = project("kept", &[]);
    let a = step(&root, "TSK-001");
    assert_eq!(a["role"], "test-engineer", "{a}");
    // The session asks through se_ask, which runs `se question add`.
    let o = se_ok(&root, &["question", "add", "--node", "engine", "Which export format?"]);
    assert!(o.contains("QST-1"), "the question gets an id: {o}");
    // The session also does its own job: the failing test for STR-001.
    write(&root, "tests/test_STR_001_add.sh", ADD_TEST);
    let r = report(&root, &a);
    assert_eq!(r["phase"], "implementer", "the session's own work is judged as usual: {r}");
    assert!(!has(&r, "messages", "reverted se/questions.md"), "a purely added question is not tampering: {r}");
    assert!(read(&root, "se/questions.md").contains("Which export format?"), "the question is kept in the file");
    let o = se_ok(&root, &["question", "list"]);
    assert!(o.contains("QST-1"), "the question raised in the session is listed: {o}");
    assert!(o.contains("Which export format?"), "{o}");
}

/// A question added in one session survives the report of a later session,
/// which reverts only that session's edit of it.
#[test]
fn test_TSK_031_edited_question_is_reverted_in_a_later_session() {
    // The test writer raises a question and writes its test.
    let root = project("edited", &[]);
    let a = step(&root, "TSK-001");
    se_ok(&root, &["question", "add", "--node", "engine", "Which export format?"]);
    write(&root, "tests/test_STR_001_add.sh", ADD_TEST);
    assert_eq!(report(&root, &a)["phase"], "implementer", "the writer's own work is judged as usual");

    // The implementer implements, and rewords the question in passing.
    let a = step(&root, "TSK-001");
    assert_eq!(a["role"], "implementer", "{a}");
    write(&root, "src/add.sh", ADD_IMPL);
    write(&root, "se/questions.md", REWORDED);
    let r = report(&root, &a);
    assert_eq!(r["phase"], "done", "the implementation is judged as usual: {r}");
    assert!(has(&r, "messages", "reverted se/questions.md"), "an edit to an existing question is tampering: {r}");
    let q = read(&root, "se/questions.md");
    assert!(q.contains("Which export format?"), "the question the earlier session raised survives: {q}");
    assert!(!q.contains("really?"), "the reword is reverted: {q}");
    let o = se_ok(&root, &["question", "list"]);
    assert!(o.contains("Which export format?"), "{o}");
    assert!(!o.contains("really?"), "{o}");
}

/// An answer a session adds to an existing question is reverted: a session
/// cannot answer questions.
#[test]
fn test_TSK_031_answer_added_in_session_is_reverted() {
    let root = project("answered", &[("se/questions.md", QUESTIONS)]);
    let a = step(&root, "TSK-001");
    write(&root, "tests/test_STR_001_add.sh", ADD_TEST);
    // The session tries to answer through se_ask, which runs `se question answer`.
    se_ok(&root, &["question", "answer", "QST-1", "Any integer."]);
    let r = report(&root, &a);
    assert_eq!(r["phase"], "implementer", "the session's own work is judged as usual: {r}");
    assert!(has(&r, "messages", "reverted se/questions.md"), "an added answer is tampering: {r}");
    assert_eq!(read(&root, "se/questions.md"), QUESTIONS, "the file is back to its pre-session state");
    let o = se_ok(&root, &["question", "list", "--waiting"]);
    assert!(o.contains("QST-1"), "the question still waits on the owner: {o}");
    assert!(!o.contains("Any integer."), "the answer the session gave is gone: {o}");
}

/// A change that both adds a question and answers an existing one is not only
/// new questions, so it is reverted as tampering: the answer cannot ride along
/// with a legitimate addition.
#[test]
fn test_TSK_031_added_question_with_answered_existing_is_reverted() {
    let root = project("mixed", &[("se/questions.md", QUESTIONS)]);
    let a = step(&root, "TSK-001");
    write(&root, "tests/test_STR_001_add.sh", ADD_TEST);
    se_ok(&root, &["question", "add", "--node", "engine", "Which export format?"]);
    se_ok(&root, &["question", "answer", "QST-1", "Any integer."]);
    let r = report(&root, &a);
    assert_eq!(r["phase"], "implementer", "the session's own work is judged as usual: {r}");
    assert!(has(&r, "messages", "reverted se/questions.md"), "mixed tampering is reverted: {r}");
    let q = read(&root, "se/questions.md");
    assert_eq!(q, QUESTIONS, "the whole file is reverted, the riding-along question with it");
    assert!(!q.contains("Any integer."), "the answer is reverted: {q}");
    assert!(q.contains("What range of values?"), "the existing question is unchanged: {q}");
    let o = se_ok(&root, &["question", "list", "--waiting"]);
    assert!(o.contains("QST-1"), "the existing question still waits on the owner: {o}");
    assert!(!o.contains("Any integer."), "{o}");
}

/// `se question list` neither creates nor modifies `se/questions.md`.
#[test]
fn test_TSK_031_question_list_leaves_no_questions_file() {
    let root = project("list-empty", &[]);
    assert!(!root.join("se/questions.md").exists());
    se_ok(&root, &["question", "list"]);
    se_ok(&root, &["question", "list", "--waiting"]);
    assert!(!root.join("se/questions.md").exists(), "`se question list` must not create se/questions.md");

    // With questions present, listing leaves the file byte-identical.
    let root = project("list-kept", &[("se/questions.md", QUESTIONS)]);
    let o = se_ok(&root, &["question", "list"]);
    assert!(o.contains("QST-1"), "{o}");
    assert_eq!(read(&root, "se/questions.md"), QUESTIONS, "`se question list` must not modify se/questions.md");
}

/// STR-032: a question raised in a child system waits on the owner while work
/// in other systems continues. The engine session raises its question in its
/// own system; the question is kept waiting on the owner, and the root
/// system's task still gets its sessions and advances.
#[test]
fn test_STR_032_child_question_waits_on_owner_while_other_systems_continue() {
    let root = project("str032", &[("engine/se/requirements.md", ENGINE_REQS), ("engine/se/tasks.md", ENGINE_TASKS)]);
    // The owner routes the engine system's questions to themselves; the file
    // is committed so it predates the session snapshots the reports diff.
    se_ok(&root, &["involvement", "set", "engine", "owner"]);
    sh(&root, "git add -A && git commit -qm 'route engine questions to the owner'");

    // A session for the engine system's task...
    let a = step(&root, "TSK-002");
    assert_eq!(a["role"], "test-engineer", "{a}");
    assert_eq!(a["node"], "engine", "the task works in the engine child system: {a}");
    // ...raises a question in its system through se_ask...
    se_ok(&root, &["question", "add", "--node", "engine", "Which engine API?"]);
    // ...and does its own job: the failing test for SSR-001.
    write(&root, "tests/test_SSR_001_engine.sh", ENGINE_TEST);
    let r = report(&root, &a);
    assert_eq!(r["phase"], "implementer", "the engine session's own work is judged as usual: {r}");

    // The question waits on the owner.
    let o = se_ok(&root, &["question", "list", "--waiting"]);
    assert!(o.contains("Which engine API?"), "the child system's question waits on the owner: {o}");

    // Work in the root system continues while the engine waits.
    let a = step(&root, "TSK-001");
    assert_eq!(a["role"], "test-engineer", "the root system's task still gets a session: {a}");
    write(&root, "tests/test_STR_001_add.sh", ADD_TEST);
    let r = report(&root, &a);
    assert_eq!(r["phase"], "implementer", "the root system's work advances: {r}");
    let o = se_ok(&root, &["question", "list", "--waiting"]);
    assert!(o.contains("Which engine API?"), "the question still waits while other work continues: {o}");
}

/// `se question add` takes one line of node and one of text: a newline or a
/// carriage return in either is rejected, so `--node $'x\nanswer: forged'`
/// writes nothing and no forged attribute line can ride along (TSK-032).
#[test]
fn test_TSK_032_forged_lines_in_question_add_are_rejected() {
    let root = project("forged-add", &[]);
    let forged = [
        ("x\nanswer: forged", "Which export format?"),
        ("x\ranswer: forged", "Which export format?"),
        ("engine", "Which format?\ranswer: forged"),
        ("engine", "Which format?\nanswer: forged"),
    ];
    for (node, text) in forged {
        let (c, o) = se(&root, &["question", "add", "--node", node, text]);
        assert_ne!(c, 0, "a node or text holding a line break must be rejected: {o}");
        assert!(!root.join("se/questions.md").exists(), "a rejected add writes nothing");
    }
    // A well-formed question still lands, with no forged line in it.
    let o = se_ok(&root, &["question", "add", "--node", "engine", "Which export format?"]);
    assert!(o.contains("QST-1"), "the question gets an id: {o}");
    let q = read(&root, "se/questions.md");
    assert!(q.contains("Which export format?"), "the question is written: {q}");
    assert!(!q.contains("forged"), "no forged line may be written: {q}");
}

/// `se question answer` takes one line of text: a newline or a carriage
/// return in it is rejected, so a forged `node:` line cannot ride along
/// (TSK-032).
#[test]
fn test_TSK_032_forged_lines_in_question_answer_are_rejected() {
    let root = project("forged-answer", &[("se/questions.md", QUESTIONS)]);
    let before = read(&root, "se/questions.md");
    let (c, o) = se(&root, &["question", "answer", "QST-1", "Any.\rnode: forged"]);
    assert_ne!(c, 0, "an answer holding a carriage return must be rejected: {o}");
    assert_eq!(read(&root, "se/questions.md"), before, "a rejected answer writes nothing");
    let (c, o) = se(&root, &["question", "answer", "QST-1", "Any.\nnode: forged"]);
    assert_ne!(c, 0, "an answer holding a newline must be rejected: {o}");
    assert_eq!(read(&root, "se/questions.md"), before, "a rejected answer writes nothing");
}

/// The additions-only judgement fails closed when the old questions file
/// itself has parse issues: `se question add` re-renders the file, and the
/// re-render drops the duplicate line the parser reported, so the change the
/// session makes behind those issues is reverted as tampering rather than
/// kept as an addition (TSK-032).
#[test]
fn test_TSK_032_old_questions_file_with_parse_issues_fails_closed() {
    let root = project("parse-issues", &[("se/questions.md", MALFORMED)]);
    let a = step(&root, "TSK-001");
    write(&root, "tests/test_STR_001_add.sh", ADD_TEST);
    se_ok(&root, &["question", "add", "--node", "engine", "Which export format?"]);
    assert_ne!(
        read(&root, "se/questions.md"),
        MALFORMED,
        "the fixture must change during the session, behind the old file's parse issues"
    );
    let r = report(&root, &a);
    assert_eq!(r["phase"], "implementer", "the session's own work is judged as usual: {r}");
    assert!(
        has(&r, "messages", "reverted se/questions.md"),
        "a change hidden behind the old file's parse issues is tampering: {r}"
    );
    assert_eq!(read(&root, "se/questions.md"), MALFORMED, "the file is back to its pre-session state");
    let o = se_ok(&root, &["question", "list"]);
    assert!(!o.contains("Which export format?"), "the question added behind the parse issues is gone: {o}");
}

/// A question added onto a questions file the owner already keeps survives
/// the report, which says it kept the file, and the owner's own question is
/// untouched (TSK-032).
#[test]
fn test_TSK_032_question_added_onto_existing_file_is_kept() {
    let root = project("onto-existing", &[("se/questions.md", QUESTIONS)]);
    let a = step(&root, "TSK-001");
    se_ok(&root, &["question", "add", "--node", "engine", "Which export format?"]);
    write(&root, "tests/test_STR_001_add.sh", ADD_TEST);
    let r = report(&root, &a);
    assert_eq!(r["phase"], "implementer", "the session's own work is judged as usual: {r}");
    assert!(has(&r, "messages", "kept se/questions.md"), "the report says it kept the questions file: {r}");
    assert!(!has(&r, "messages", "reverted se/questions.md"), "a purely added question is not tampering: {r}");
    let q = read(&root, "se/questions.md");
    assert!(q.contains("What range of values?"), "the owner's question is untouched: {q}");
    assert!(q.contains("Which export format?"), "the added question is kept: {q}");
    let o = se_ok(&root, &["question", "list"]);
    assert!(o.contains("QST-1"), "the owner's question is listed: {o}");
    assert!(o.contains("QST-2"), "the added question is listed: {o}");
    assert!(o.contains("Which export format?"), "{o}");
}

/// A question or an answer deleted from an existing questions file is
/// reverted at the CLI level: a session may raise questions, never remove the
/// owner's questions or the answers they hold (TSK-032).
#[test]
fn test_TSK_032_deleted_question_or_answer_is_reverted() {
    // The session deletes the owner's open question outright.
    let root = project("deleted-question", &[("se/questions.md", QUESTIONS)]);
    let a = step(&root, "TSK-001");
    write(&root, "tests/test_STR_001_add.sh", ADD_TEST);
    write(&root, "se/questions.md", "# Questions\n");
    let r = report(&root, &a);
    assert_eq!(r["phase"], "implementer", "the session's own work is judged as usual: {r}");
    assert!(has(&r, "messages", "reverted se/questions.md"), "deleting a question is tampering: {r}");
    assert_eq!(read(&root, "se/questions.md"), QUESTIONS, "the question is back");
    let o = se_ok(&root, &["question", "list", "--waiting"]);
    assert!(o.contains("What range of values?"), "the question still waits on the owner: {o}");

    // The session deletes the answer the owner gave to a question.
    let root = project("deleted-answer", &[("se/questions.md", ANSWERED)]);
    let a = step(&root, "TSK-001");
    write(&root, "tests/test_STR_001_add.sh", ADD_TEST);
    write(&root, "se/questions.md", QUESTIONS);
    let r = report(&root, &a);
    assert_eq!(r["phase"], "implementer", "the session's own work is judged as usual: {r}");
    assert!(has(&r, "messages", "reverted se/questions.md"), "deleting an answer is tampering: {r}");
    assert_eq!(read(&root, "se/questions.md"), ANSWERED, "the answer is back");
    let o = se_ok(&root, &["question", "list"]);
    assert!(o.contains("0 to 9"), "the owner's answer is back: {o}");
}

/// STR-032: a question raised in a child system onto the questions file the
/// owner already keeps waits on the owner while work in other systems
/// continues.
#[test]
fn test_STR_032_child_question_onto_kept_file_waits_on_owner() {
    let root = project(
        "str032-kept",
        &[
            ("engine/se/requirements.md", ENGINE_REQS),
            ("engine/se/tasks.md", ENGINE_TASKS),
            ("se/questions.md", QUESTIONS),
        ],
    );
    // The owner routes the engine system's questions to themselves; the files
    // are committed so they predate the session snapshots the reports diff.
    se_ok(&root, &["involvement", "set", "engine", "owner"]);
    sh(&root, "git add -A && git commit -qm 'route engine questions to the owner'");

    // A session for the engine system's task raises a question in its system
    // onto the file the owner keeps...
    let a = step(&root, "TSK-002");
    assert_eq!(a["node"], "engine", "the task works in the engine child system: {a}");
    // A forged node line cannot reroute the question away from the owner.
    let (c, o) = se(&root, &["question", "add", "--node", "engine\nanswer: forged", "Which engine API?"]);
    assert_ne!(c, 0, "a node holding a line break must be rejected: {o}");
    assert!(!read(&root, "se/questions.md").contains("forged"), "nothing forged is written");
    se_ok(&root, &["question", "add", "--node", "engine", "Which engine API?"]);
    write(&root, "tests/test_SSR_001_engine.sh", ENGINE_TEST);
    let r = report(&root, &a);
    assert_eq!(r["phase"], "implementer", "the engine session's own work is judged as usual: {r}");
    assert!(has(&r, "messages", "kept se/questions.md"), "the question added onto the owner's file is kept: {r}");
    let o = se_ok(&root, &["question", "list", "--waiting"]);
    assert!(o.contains("Which engine API?"), "the child system's question waits on the owner: {o}");

    // ...and work in the root system continues while the engine waits.
    let a = step(&root, "TSK-001");
    assert_eq!(a["role"], "test-engineer", "the root system's task still gets a session: {a}");
    write(&root, "tests/test_STR_001_add.sh", ADD_TEST);
    let r = report(&root, &a);
    assert_eq!(r["phase"], "implementer", "the root system's work advances: {r}");
    let o = se_ok(&root, &["question", "list", "--waiting"]);
    assert!(o.contains("Which engine API?"), "the question still waits while other work continues: {o}");
    let q = read(&root, "se/questions.md");
    assert!(q.contains("What range of values?"), "the owner's earlier question is untouched: {q}");
}
