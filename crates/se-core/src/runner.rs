//! Task runner (spec 9.3 to 9.6). The core decides what runs next, compiles
//! briefs, and verifies every session's result itself: it diffs the tree,
//! reverts writes outside the allowlist, restores locked tests, runs the gate
//! and judges evidence. A harness only executes the actions it is given.

use crate::edit::{self, Changes, Edit};
use crate::evidence;
use crate::gate;
use crate::git;
use crate::glob;
use crate::item::{Id, Item};
use crate::lint::statement;
use crate::plan::{PLAN_FILE, Plan};
use crate::project::{Project, SE_DIR};
use crate::question;
use crate::vcrm::{self, Status};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

pub const RUNS_DIR: &str = "se/.runs";
pub const PROGRESS_FILE: &str = "se/progress.md";
pub const LEDGER_FILE: &str = "se/reviews/ledger.jsonl";
/// Written by the core or the executor, never by agents; not part of session
/// diffs, and left out of the clean copies the gate runs on (CHG-041).
pub(crate) const SNAP_EXCLUDES: &[&str] = &["se/.runs", "se/.results"];
const ALWAYS_DENY: &[&str] = &["se/**", "se/project-plan.md", ".git/**", ".maki/**"];
/// Characters per token, for brief size estimates.
const CHARS_PER_TOKEN: usize = 4;
/// Failure output kept for feedback; the end is where failures are summarised.
const FEEDBACK_LINES: usize = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Role {
    TestEngineer,
    Implementer,
    Assessor,
}

impl Role {
    pub fn name(self) -> &'static str {
        match self {
            Role::TestEngineer => "test-engineer",
            Role::Implementer => "implementer",
            Role::Assessor => "assessor",
        }
    }

    pub fn parse(s: &str) -> Option<Role> {
        [Role::TestEngineer, Role::Implementer, Role::Assessor].into_iter().find(|r| r.name() == s)
    }

    fn prompt(self) -> &'static str {
        match self {
            Role::TestEngineer => include_str!("../../../knowledge/prompts/test-engineer.md"),
            Role::Implementer => include_str!("../../../knowledge/prompts/implementer.md"),
            Role::Assessor => include_str!("../../../knowledge/prompts/assessor.md"),
        }
    }

    fn tools(self) -> &'static [&'static str] {
        match self {
            Role::TestEngineer | Role::Implementer => {
                &["read", "grep", "glob", "index", "write", "edit", "se_gate", "se_ask", "se_ref"]
            }
            Role::Assessor => &["read", "grep", "glob", "index", "se_ref"],
        }
    }
}

#[derive(Debug, Clone)]
pub struct RoleCfg {
    pub tier: String,
    pub thinking: String,
    pub iterations: u32,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub test_paths: Vec<String>,
    pub toolchain_files: Vec<String>,
    pub roles: BTreeMap<Role, RoleCfg>,
    /// `## Review scope` is `all`: every task that wrote tests gets an independent review, not only key items.
    pub review_all: bool,
    /// `## Mutation scope` entries (requirement IDs or file globs): the items
    /// whose implementations need mutation testing, overriding the key and
    /// critical default. `None` when the plan sets no scope.
    pub mutation_scope: Option<Vec<String>>,
}

fn globs_in(semp: &Plan, section: &str) -> Option<Vec<String>> {
    let body = semp.section(section)?;
    let v: Vec<String> = body
        .lines()
        .map(|l| l.trim().trim_start_matches(['-', '*']).trim())
        .filter(|l| !l.is_empty() && !l.starts_with('|'))
        .flat_map(|l| l.split(',').map(|s| s.trim().trim_matches('`').to_owned()).collect::<Vec<_>>())
        .filter(|s| !s.is_empty())
        .collect();
    Some(v)
}

impl Config {
    /// From the SEMP `## Test paths`, `## Toolchain files` and `## Roles` sections, with defaults.
    pub fn from_plan(semp: &Plan) -> Config {
        let mut roles = BTreeMap::from([
            (Role::TestEngineer, RoleCfg { tier: "medium".into(), thinking: "high".into(), iterations: 6 }),
            (Role::Implementer, RoleCfg { tier: "medium".into(), thinking: "high".into(), iterations: 8 }),
            (Role::Assessor, RoleCfg { tier: "strong".into(), thinking: "high".into(), iterations: 1 }),
        ]);
        for row in semp.table("Roles").unwrap_or_default() {
            let Some(role) = row.first().and_then(|r| Role::parse(&r.to_lowercase())) else { continue };
            let cfg = roles.get_mut(&role).expect("all roles have defaults");
            if let Some(t) = row.get(1).filter(|s| !s.is_empty()) {
                cfg.tier = t.clone();
            }
            if let Some(t) = row.get(2).filter(|s| !s.is_empty()) {
                cfg.thinking = t.clone();
            }
            if let Some(n) = row.get(3).and_then(|s| s.parse().ok()) {
                cfg.iterations = n;
            }
        }
        Config {
            test_paths: globs_in(semp, "Test paths")
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| vec!["tests/**".into()]),
            toolchain_files: globs_in(semp, "Toolchain files").unwrap_or_default(),
            roles,
            review_all: semp.section("Review scope").is_some_and(|b| {
                b.lines().any(|l| l.trim().trim_start_matches(['-', '*']).trim().eq_ignore_ascii_case("all"))
            }),
            mutation_scope: globs_in(semp, "Mutation scope").filter(|v| !v.is_empty()),
        }
    }

    fn deny(&self) -> Vec<String> {
        ALWAYS_DENY.iter().map(|s| s.to_string()).chain(self.toolchain_files.iter().cloned()).collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Phase {
    Writer,
    Implementer,
    Review,
    Done,
    Blocked,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Run {
    pub id: String,
    pub role: Role,
    pub snapshot: String,
    pub write_allow: Vec<String>,
    pub action: Value,
    /// Gate modes whose run changed the tree while this session ran (CHG-030):
    /// tampering, which `report` fails, naming the mode.
    #[serde(default)]
    pub tampered: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskState {
    pub task: String,
    pub phase: Phase,
    pub run: Option<Run>,
    pub seq: u32,
    /// Tree at the first step; the task's commit covers everything changed since.
    pub start_tree: Option<String>,
    pub locked: BTreeMap<String, String>,
    pub locked_tree: Option<String>,
    pub writer_failures: u32,
    pub impl_failures: u32,
    pub review_failures: u32,
    pub escalated: bool,
    pub feedback: Vec<String>,
    pub log: Vec<String>,
    pub reason: Option<String>,
    /// Whether the run drives this task alone (`se step --task`, `se run
    /// --task`): such a run ends with the task, so the task is committed in
    /// the report that accepts it. An open-ended run starts further sessions
    /// for other tasks, so a finished task's `feat` commit is held back
    /// (`pending`) until the run stops, when no session can change the tree
    /// under it any more.
    #[serde(default)]
    pub dedicated: bool,
    /// Paths of the `feat` commit held back for a task finished by an
    /// open-ended run, committed when the run stops.
    #[serde(default)]
    pub pending: Option<Vec<String>>,
    /// Code fingerprint the clean-copy verifying gate passed on.
    #[serde(default)]
    pub verified: Option<String>,
}

impl TaskState {
    fn new(task: &str, phase: Phase) -> TaskState {
        TaskState {
            task: task.to_owned(),
            phase,
            run: None,
            seq: 0,
            start_tree: None,
            locked: BTreeMap::new(),
            locked_tree: None,
            writer_failures: 0,
            impl_failures: 0,
            review_failures: 0,
            escalated: false,
            feedback: vec![],
            log: vec![],
            reason: None,
            dedicated: false,
            pending: None,
            verified: None,
        }
    }
}

fn state_path(root: &Path, task: &str) -> PathBuf {
    root.join(RUNS_DIR).join(task).join("state.json")
}

pub fn load_state(root: &Path, task: &str) -> Option<TaskState> {
    serde_json::from_str(&std::fs::read_to_string(state_path(root, task)).ok()?).ok()
}

/// Blocks a task with a reason, dropping any run in flight.
pub fn block(root: &Path, task: &str, reason: &str) -> Result<(), String> {
    gate::locked(root, || {
        let mut st = load_state(root, task).ok_or_else(|| format!("no state for {task}"))?;
        st.phase = Phase::Blocked;
        st.reason = Some(reason.to_owned());
        st.run = None;
        save_state(root, &st)
    })?
}

pub(crate) fn save_state(root: &Path, s: &TaskState) -> Result<(), String> {
    let p = state_path(root, &s.task);
    std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
    std::fs::write(&p, serde_json::to_string_pretty(s).unwrap()).map_err(|e| e.to_string())
}

fn matches_any(path: &Path, globs: &[String]) -> bool {
    let s = path.to_string_lossy();
    globs.iter().any(|g| glob::to_regex(g).is_match(&s))
}

fn seg_overlap(a: &str, b: &str) -> bool {
    if a == b || a == "*" || b == "*" {
        return true;
    }
    if !a.contains(['*', '?']) && !b.contains(['*', '?']) {
        return false;
    }
    glob::to_regex(a).is_match(b) || glob::to_regex(b).is_match(a) || a.contains(['*', '?']) && b.contains(['*', '?'])
}

fn segs_overlap(a: &[&str], b: &[&str]) -> bool {
    match (a.first(), b.first()) {
        (None, None) => true,
        (Some(&"**"), _) => segs_overlap(&a[1..], b) || (!b.is_empty() && segs_overlap(a, &b[1..])),
        (_, Some(&"**")) => segs_overlap(a, &b[1..]) || (!a.is_empty() && segs_overlap(&a[1..], b)),
        (Some(x), Some(y)) => seg_overlap(x, y) && segs_overlap(&a[1..], &b[1..]),
        _ => false,
    }
}

/// Whether two path globs can match a common path (conservative).
fn globs_overlap(a: &str, b: &str) -> bool {
    let (sa, sb): (Vec<&str>, Vec<&str>) = (a.split('/').collect(), b.split('/').collect());
    segs_overlap(&sa, &sb)
}

static TEST_FN: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    regex::Regex::new(r#"(?:\bfn|\bdef|\bfunction)\s+([A-Za-z0-9_]+)|\b(?:it|test)\(\s*["'`]([^"'`]+)["'`]|<testcase\s+name="([^"]+)""#).unwrap()
});

/// Names a test file gives its tests: its file stem and each declared test.
fn test_names(f: &Path, text: &str) -> Vec<String> {
    let mut v: Vec<String> = f.file_stem().map(|s| s.to_string_lossy().into_owned()).into_iter().collect();
    v.extend(
        TEST_FN.captures_iter(text).filter_map(|c| c.get(1).or(c.get(2)).or(c.get(3)).map(|m| m.as_str().to_owned())),
    );
    v
}

fn allowed(path: &Path, allow: &[String], deny: &[String]) -> bool {
    matches_any(path, allow) && !matches_any(path, deny)
}

/// Whether a changed path is the questions file and the change only adds new
/// questions, so what a session raised through se_ask survives the report.
fn questions_added(root: &Path, tree: &str, path: &Path) -> bool {
    if path != Path::new(question::QUESTIONS_FILE) {
        return false;
    }
    // Fail closed: any git or read error means the change is reverted.
    let listed = git::files_at(root, tree, "se");
    if listed.is_empty() {
        return false; // the snapshot could not be read
    }
    let old = if listed.iter().any(|p| p == path) {
        match git::show(root, tree, path) {
            Some(s) => Some(s),
            None => return false,
        }
    } else {
        None
    };
    let Ok(new) = std::fs::read_to_string(root.join(path)) else {
        return false; // deleted or unreadable
    };
    question::additions_only(old.as_deref(), &new)
}

/// The literal directory prefix of a glob, for conservative overlap checks.
fn literal(g: &str) -> &str {
    let cut = g.find(['*', '?']).unwrap_or(g.len());
    &g[..cut]
}

fn overlap(a: &[String], b: &[String]) -> bool {
    a.iter().any(|x| b.iter().any(|y| literal(x).starts_with(literal(y)) || literal(y).starts_with(literal(x))))
}

/// Items a task delivers, and which of them need tests written first.
fn task_items<'a>(p: &'a Project, task: &Item) -> Vec<&'a Item> {
    task.ids("see").iter().filter_map(|id| p.get(id)).filter(|i| !i.is_retired()).collect()
}

fn needs_tests(i: &Item) -> bool {
    i.list("verify").contains(&"T") && i.get("existing") != Some("yes")
}

fn is_key(i: &Item) -> bool {
    i.get("key") == Some("yes") || i.get("critical") == Some("yes")
}

/// Whether an item's implementation needs mutation testing: key and critical
/// items by default, or items inside the plan's `## Mutation scope` when it
/// sets one. A scope entry names a requirement ID or a file glob, and an item
/// is inside the scope when an entry matches its ID or the task's product code.
fn needs_mutation(scope: Option<&[String]>, i: &Item, product: &[String]) -> bool {
    match scope {
        None => is_key(i),
        Some(entries) => entries.iter().any(|e| {
            let re = glob::to_regex(e);
            re.is_match(&i.id.raw) || product.iter().any(|p| re.is_match(p))
        }),
    }
}

fn owns(task: &Item) -> Vec<String> {
    task.list("owns").into_iter().map(str::to_owned).collect()
}

/// The phase a task with no saved state starts in (spec 9.4): the writer
/// when an item it delivers needs tests, the implementer otherwise. The
/// phase a reopened task is put back to (CHG-052).
pub(crate) fn start_phase(p: &Project, t: &Item) -> Phase {
    if task_items(p, t).iter().any(|i| needs_tests(i)) { Phase::Writer } else { Phase::Implementer }
}

#[derive(Debug)]
pub enum Next {
    Task(Id),
    Empty,
    OnlyBlocked(Vec<String>),
}

/// Spec 9.6: tasks whose `after:` are done, never two active tasks with overlapping `owns:`.
/// With `fresh`, tasks that already have a session running are skipped, so a
/// parallel executor gets new work.
pub fn next(root: &Path, p: &Project, fresh: bool) -> Next {
    let mut tasks: Vec<&Item> = p.items().filter(|i| i.id.prefix == "TSK" && !i.is_retired()).collect();
    tasks.sort_by(|a, b| a.id.cmp(&b.id));
    let status = |i: &Item| i.get("status").unwrap_or("todo").to_owned();
    let state = |i: &Item| load_state(root, &i.id.raw);
    let active: Vec<&Item> = tasks.iter().copied().filter(|t| state(t).is_some_and(|s| s.run.is_some())).collect();
    let open: Vec<&Item> = tasks.iter().copied().filter(|t| status(t) != "done").collect();
    if open.is_empty() {
        return Next::Empty;
    }
    let mut waiting = Vec::new();
    // Tasks already under way first, then in ID order.
    let mut order = open.clone();
    order.sort_by_key(|t| (state(t).is_none(), t.id.clone()));
    for t in order {
        let st = state(t);
        if fresh && st.as_ref().is_some_and(|s| s.run.is_some()) {
            continue;
        }
        if status(t) == "blocked" || st.as_ref().is_some_and(|s| s.phase == Phase::Blocked) {
            waiting.push(format!("{} blocked", t.id));
            continue;
        }
        let pending: Vec<String> = t
            .ids("after")
            .iter()
            .filter(|a| p.get(a).is_none_or(|x| x.get("status") != Some("done")))
            .map(|a| a.raw.clone())
            .collect();
        if !pending.is_empty() {
            waiting.push(format!("{} after {}", t.id, pending.join(", ")));
            continue;
        }
        let clash = active.iter().find(|a| a.id != t.id && overlap(&owns(a), &owns(t)));
        if let Some(a) = clash {
            waiting.push(format!("{} owns overlap with active {}", t.id, a.id));
            continue;
        }
        return Next::Task(t.id.clone());
    }
    Next::OnlyBlocked(waiting)
}

fn set_status(p: &Project, id: &Id, status: &str) -> Result<(), String> {
    let changes = Changes { set: vec![("status".into(), status.into())], ..Default::default() };
    edit::apply(p, Edit::Update { id: id.clone(), changes }).map(|_| ()).map_err(|e| match e {
        edit::Error::Rejected(fs) => fs.iter().map(|f| f.message.clone()).collect::<Vec<_>>().join("; "),
        e => e.to_string(),
    })
}

fn next_tier(t: &str) -> &str {
    match t {
        "fast" => "medium",
        _ => "strong",
    }
}

fn item_block(p: &Project, i: &Item, out: &mut String) {
    out.push_str(&format!("\n### {} {}\n", i.id, i.title));
    let st = statement(i);
    if !st.is_empty() {
        out.push_str(&format!("{st}\n"));
    }
    for k in ["class", "verify", "criteria", "check", "key", "critical", "existing"] {
        if let Some(v) = i.get(k) {
            out.push_str(&format!("- {k}: {v}\n"));
        }
    }
    if needs_tests(i) {
        out.push_str("- needs tests: yes\n");
    }
    for parent in i.ids("from").iter().filter_map(|id| p.get(id)) {
        out.push_str(&format!("- derived from {} {}: {}\n", parent.id, parent.title, statement(parent)));
    }
}

fn compile_brief(p: &Project, task: &Item, role: Role, st: &TaskState, cfg: &Config, write_allow: &[String]) -> String {
    let mut b = format!("# {} {}\n\nRole: {}.\n", task.id, task.title, role.name());
    let st_task = statement(task);
    if !st_task.is_empty() {
        b.push_str(&format!("\n{st_task}\n"));
    }
    b.push_str("\n## Items\n");
    for i in task_items(p, task) {
        item_block(p, i, &mut b);
    }
    b.push_str("\n## Paths\n");
    if write_allow.is_empty() {
        b.push_str("- You may not write any files.\n");
    } else {
        b.push_str(&format!("- You may write: {}\n", write_allow.join(", ")));
    }
    if role == Role::TestEngineer {
        b.push_str(&format!("- Test paths: {}\n", cfg.test_paths.join(", ")));
    }
    if !st.locked.is_empty() {
        let l: Vec<&str> = st.locked.keys().map(String::as_str).collect();
        b.push_str(&format!("- Locked tests (read only): {}\n", l.join(", ")));
    }
    match role {
        Role::TestEngineer => {
            let red = match task.get("red-base").map(str::trim).filter(|b| !b.is_empty()) {
                Some(base) => {
                    b.push_str(&format!(
                        "\n## Red base\nThis task has red-base {base}: its tests must fail against the code as it was at that commit and pass now.\n"
                    ));
                    format!("the tests fail against the code at {base} and pass against the current code")
                }
                None => "the tests fail against the current code".to_owned(),
            };
            b.push_str(&format!(
                "\n## Done when\nEvery item marked \"needs tests\" has a test naming its ID, `se_gate fast` passes, and {red}.\n"
            ));
        }
        Role::Implementer => b.push_str("\n## Done when\n`se_gate full` is green and every item above is satisfied.\n"),
        Role::Assessor => b.push_str("\n## Done when\nYou have reviewed the change and ended with a VERDICT line.\n"),
    }
    if !st.feedback.is_empty() {
        b.push_str("\n## Previous attempt\n");
        for f in &st.feedback {
            b.push_str(&format!("{f}\n"));
        }
    }
    b
}

/// The next action for the executor (spec 9.4).
pub fn step(root: &Path, task: Option<&Id>, fresh: bool) -> Result<Value, String> {
    gate::locked(root, || step_locked(root, task, fresh))?
}

fn step_locked(root: &Path, task: Option<&Id>, fresh: bool) -> Result<Value, String> {
    let p = Project::load(root).map_err(|e| e.to_string())?;
    let id = match task {
        Some(t) => t.clone(),
        None => match next(root, &p, fresh) {
            Next::Task(t) => t,
            Next::Empty => {
                flush_pending(root, &p)?;
                return Ok(json!({"schema": 1, "action": "done", "reason": "no open tasks"}));
            }
            Next::OnlyBlocked(w) => {
                flush_pending(root, &p)?;
                return Ok(json!({"schema": 1, "action": "wait", "reason": w.join("; ")}));
            }
        },
    };
    let t = p.get(&id).filter(|i| i.id.prefix == "TSK").ok_or_else(|| format!("{id} is not a task"))?;
    let mut st = load_state(root, &t.id.raw).unwrap_or_else(|| TaskState::new(&t.id.raw, start_phase(&p, t)));
    // Record which kind of run drives the task: a dedicated run commits the
    // task in the report that accepts it, an open-ended one when it stops.
    // The resumed run of a killed process must be re-marked, so the flag is
    // persisted before the pending session is handed back.
    let dedicated = task.is_some();
    if st.dedicated != dedicated {
        st.dedicated = dedicated;
        if st.run.is_some() {
            save_state(root, &st)?;
        }
    }
    if let Some(r) = &st.run {
        return Ok(r.action.clone());
    }
    let role = match st.phase {
        Phase::Done => {
            flush_pending(root, &p)?;
            return Ok(json!({"schema": 1, "action": "done", "task": st.task}));
        }
        Phase::Blocked => {
            flush_pending(root, &p)?;
            return Ok(json!({"schema": 1, "action": "blocked", "task": st.task, "reason": st.reason}));
        }
        Phase::Writer => Role::TestEngineer,
        Phase::Implementer => Role::Implementer,
        Phase::Review => Role::Assessor,
    };
    if t.get("status").unwrap_or("todo") == "todo" {
        set_status(&p, &t.id, "doing")?;
    }
    let p = Project::load(root).map_err(|e| e.to_string())?;
    let t = p.get(&id).expect("task still present");
    let semp = Plan::load(root).map_err(|e| e.to_string())?;
    let cfg = Config::from_plan(&semp);
    let deny = cfg.deny();
    let task_owns = owns(t);
    {
        let clash: Vec<String> =
            task_owns.iter().filter(|o| cfg.test_paths.iter().any(|tp| globs_overlap(o, tp))).cloned().collect();
        if !clash.is_empty() {
            return Ok(json!({"schema": 1, "action": "blocked", "task": st.task,
                "reason": format!("owned paths overlap the plan's test paths: {}", clash.join(", "))}));
        }
    }
    let write_allow: Vec<String> = match role {
        Role::TestEngineer => cfg.test_paths.iter().chain(task_owns.iter()).cloned().collect(),
        Role::Implementer => task_owns.clone(),
        Role::Assessor => vec![],
    };
    let snapshot = git::snapshot(root, SNAP_EXCLUDES)?;
    st.start_tree.get_or_insert_with(|| snapshot.clone());
    st.seq += 1;
    let run_id = format!("{}/{:03}-{}", st.task, st.seq, role.name());
    let dir = root.join(RUNS_DIR).join(&run_id);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let brief = compile_brief(&p, t, role, &st, &cfg, &write_allow);
    std::fs::write(dir.join("brief.md"), &brief).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("prompt.md"), role.prompt()).map_err(|e| e.to_string())?;
    let rc = &cfg.roles[&role];
    let tier = if role == Role::Implementer && st.escalated { next_tier(&rc.tier).to_owned() } else { rc.tier.clone() };
    let rel = |f: &str| format!("{RUNS_DIR}/{run_id}/{f}");
    let goal = match role {
        Role::Implementer => json!({"command": ["se", "gate", "full"], "max_iterations": rc.iterations}),
        _ => Value::Null,
    };
    let action = json!({
        "schema": 1,
        "action": "spawn",
        "run_id": run_id,
        "role": role.name(),
        "node": crate::project::Project::node_of(&t.file),
        "task": st.task,
        "brief_path": rel("brief.md"),
        "prompt_path": rel("prompt.md"),
        "brief_tokens": brief.len() / CHARS_PER_TOKEN,
        "tier": tier,
        "escalated": role == Role::Implementer && st.escalated,
        "reviewer_tier": cfg.roles[&Role::Assessor].tier,
        "distinct_from": if role == Role::Assessor { json!("implementer") } else { Value::Null },
        "thinking": rc.thinking,
        "max_turns": rc.iterations * 10,
        "tools": role.tools(),
        "write_allow": write_allow,
        "deny": deny,
        "goal": goal,
        "worktree": Value::Null,
    });
    st.run = Some(Run { id: run_id, role, snapshot, write_allow, action: action.clone(), tampered: vec![] });
    save_state(root, &st)?;
    Ok(action)
}

fn tail(s: &str, n: usize) -> String {
    let lines: Vec<&str> = s.lines().collect();
    lines[lines.len().saturating_sub(n)..].join("\n")
}

static VERDICT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^\s*VERDICT:\s*(pass-with-actions|pass|fail)\s*$").unwrap());

/// Verifies a finished session and advances the task (spec 9.3).
pub fn report(root: &Path, run_id: &str, output: Option<&str>) -> Result<Value, String> {
    gate::locked(root, || report_locked(root, run_id, output))?
}

fn report_locked(root: &Path, run_id: &str, output: Option<&str>) -> Result<Value, String> {
    let task = run_id.split('/').next().unwrap_or_default();
    let mut st = load_state(root, task).ok_or_else(|| format!("no state for {task}"))?;
    let run = st
        .run
        .clone()
        .filter(|r| r.id == run_id)
        .ok_or_else(|| format!("{run_id} is not the current run of {task}"))?;
    let semp = Plan::load(root).map_err(|e| e.to_string())?;
    let cfg = Config::from_plan(&semp);
    let deny = cfg.deny();
    let mut msgs = Vec::new();

    // 1. Revert anything outside the write allowlist.
    let now = git::snapshot(root, SNAP_EXCLUDES)?;
    let mut kept = Vec::new();
    for path in git::changed(root, &run.snapshot, &now)? {
        let authorised = st.locked.contains_key(&path.display().to_string())
            && crate::change::approves_path_at(root, &run.snapshot, &path.display().to_string());
        if authorised || allowed(&path, &run.write_allow, &deny) {
            kept.push(path);
        } else if questions_added(root, &run.snapshot, &path) {
            // se_ask raises questions through `se question add`, which writes
            // se/questions.md; additions are that session's own questions.
            msgs.push(format!("kept {} (questions added)", path.display()));
            kept.push(path);
        } else {
            git::restore(root, &run.snapshot, &path)?;
            msgs.push(format!("tamper: reverted {} (outside the write allowlist)", path.display()));
        }
    }
    // 2. Locked tests must be byte-identical.
    if let Some(lt) = &st.locked_tree {
        for (path, hash) in &mut st.locked {
            let pb = PathBuf::from(path);
            let now_hash = git::blob_hash(root, &pb);
            if now_hash.as_deref() != Some(hash.as_str()) {
                if let Some(h) = now_hash.filter(|_| crate::change::approves_path_at(root, &run.snapshot, path)) {
                    *hash = h;
                    msgs.push(format!("locked test {path} changed under an approved CHG"));
                    continue;
                }
                git::restore(root, lt, &pb)?;
                kept.retain(|k| k != &pb);
                msgs.push(format!("tamper: restored locked test {path}"));
            }
        }
    }
    st.run = None;
    st.log.extend(msgs.iter().cloned());

    let p = Project::load(root).map_err(|e| e.to_string())?;
    let t = p.get(&Id::parse(task).ok_or("bad task id")?).ok_or_else(|| format!("{task} no longer exists"))?.clone();
    let items: Vec<Item> = task_items(&p, &t).into_iter().cloned().collect();
    // 3. A gate run that changed the tree under this session is tampering
    // (CHG-030): the session's work is not accepted, and the task keeps its
    // phase, so a later session starts again from the same point.
    let mut ledger = None;
    let mut failures = if run.tampered.is_empty() {
        match run.role {
            Role::TestEngineer => verify_writer(root, &p, &cfg, &t, &mut st, &kept, &mut msgs)?,
            Role::Implementer => verify_implementer(root, &p, &t, &items, &mut st, &kept, &mut msgs)?,
            Role::Assessor => verify_review(root, &t, &mut st, output, &mut msgs, &mut ledger)?,
        }
    } else {
        let f: Vec<String> = run
            .tampered
            .iter()
            .map(|mode| {
                format!("tamper: the tree changed while gate {mode} ran in this session; its results are not accepted")
            })
            .collect();
        st.feedback = f.clone();
        f
    };
    st.log.extend(failures.iter().cloned());
    if st.phase == Phase::Done {
        if let Err(e) = finish(root, &t, &mut st, &mut msgs, ledger.as_deref()) {
            // A refused finish is a failed report: the task goes back to
            // the implementer to pass the verifying gate again.
            st.log.push(e.clone());
            st.feedback = vec![e.clone()];
            st.phase = Phase::Implementer;
            failures.push(e);
        }
    } else if let Some(line) = &ledger {
        write_ledger(root, line)?;
    }
    save_state(root, &st)?;
    if st.phase == Phase::Blocked {
        let p = Project::load(root).map_err(|e| e.to_string())?;
        set_status(&p, &t.id, "blocked")?;
    }
    Ok(json!({"schema": 1, "task": st.task, "phase": st.phase, "ok": failures.is_empty(),
        "messages": msgs, "failures": failures, "reason": st.reason}))
}

/// `--relock`: each locked test whose blob differs from its lock hash moves
/// the hash to the changed content, but only when a CHG the owner approved
/// and committed after the lock names the file: the CHG-030 rule `report`
/// applies, read at HEAD and at the tree the lock was taken on, so a record
/// that stood before the lock authorises nothing. Anything else refuses the
/// rewind naming the file (STR-002).
fn relock_locked(root: &Path, st: &mut TaskState, msgs: &mut Vec<String>) -> Result<(), String> {
    let base = st.locked_tree.clone();
    let mut updates: Vec<(String, Option<String>)> = Vec::new();
    for (path, hash) in &st.locked {
        let now = git::blob_hash(root, &PathBuf::from(path));
        if now.as_deref() == Some(hash.as_str()) {
            continue;
        }
        let approved = crate::change::approves_path_at(root, "HEAD", path)
            && !base.as_deref().map(|b| crate::change::approves_path_at(root, b, path)).unwrap_or(true);
        if !approved {
            return Err(format!(
                "locked test {path} differs from its lock; record a CHG the owner approves, naming {path}, commit it after the lock, then rewind with --relock"
            ));
        }
        updates.push((path.clone(), now));
    }
    for (path, now) in updates {
        match now {
            Some(h) => {
                st.locked.insert(path.clone(), h);
                msgs.push(format!("relocked {path} under an approved CHG"));
            }
            None => {
                st.locked.remove(&path);
                msgs.push(format!("unlocked {path}: an approved CHG removes it"));
            }
        }
    }
    Ok(())
}

/// SYR-028 (CHG-034): the owner moves a task back to a phase, clearing the
/// blocked reason, the current run and the target phase's failure counter,
/// and may re-lock a changed test under change control. An owner command, not
/// part of the executor protocol (IF-001 unchanged): it refuses to run inside
/// a session, while one of the task's sessions is open, and `--to review`
/// unless the code still equals the tree the verifying gate passed.
pub fn rewind(root: &Path, task: &Id, to: &str, relock: bool) -> Result<Value, String> {
    gate::locked(root, || rewind_locked(root, task, to, relock))?
}

fn rewind_locked(root: &Path, task: &Id, to: &str, relock: bool) -> Result<Value, String> {
    if std::env::var_os("SE_ACTION").is_some() {
        return Err("rewind is an owner command; it cannot run inside a session".into());
    }
    let phase = match to {
        "writer" => Phase::Writer,
        "implementer" => Phase::Implementer,
        "review" => Phase::Review,
        other => return Err(format!("--to must be writer, implementer or review, not {other}")),
    };
    let mut st = load_state(root, &task.raw).ok_or_else(|| format!("no state for {}", task.raw))?;
    if let Some(r) = &st.run {
        return Err(format!("a session of {} is running ({}); report it first", st.task, r.id));
    }
    // Review is re-entered only on the tree that passed the verifying gate;
    // anything else needs an implementer session again.
    if phase == Phase::Review {
        let fp = git::fingerprint(root)?;
        if st.verified.as_deref() != Some(fp.as_str()) {
            return Err(
                "the code no longer equals the tree that passed the verifying gate; rewind to implementer instead"
                    .into(),
            );
        }
    }
    let mut msgs = Vec::new();
    let p = Project::load(root).map_err(|e| e.to_string())?;
    let t = p.get(task).filter(|i| i.id.prefix == "TSK").ok_or_else(|| format!("{task} is not a task"))?;
    if relock {
        relock_locked(root, &mut st, &mut msgs)?;
    }
    st.phase = phase;
    st.reason = None;
    st.run = None;
    match phase {
        Phase::Writer => st.writer_failures = 0,
        Phase::Implementer => st.impl_failures = 0,
        Phase::Review => st.review_failures = 0,
        _ => {}
    }
    set_status(&p, &t.id, "doing")?;
    st.log.push(format!("owner rewound the task to {to}"));
    st.log.extend(msgs.iter().cloned());
    let prog = root.join(PROGRESS_FILE);
    let prev = std::fs::read_to_string(&prog).unwrap_or_default();
    std::fs::write(&prog, format!("{prev}- {} rewound to {to}: {}\n", t.id, t.title)).map_err(|e| e.to_string())?;
    save_state(root, &st)?;
    Ok(json!({"schema": 1, "task": st.task, "phase": st.phase, "messages": msgs}))
}

fn gate_failure(r: &gate::GateRun, mode: &str) -> Option<String> {
    if let Some(u) = &r.unstamped {
        return Some(format!("gate {mode}: {u}"));
    }
    (r.code != 0).then(|| format!("gate {mode} exit {}:\n{}", r.code, tail(&r.output, FEEDBACK_LINES)))
}

fn rows_for(root: &Path, p: &Project, fp: Option<&str>) -> Vec<vcrm::Row> {
    let semp = Plan::load(root).unwrap_or_else(|_| Plan::parse(""));
    let envs: Vec<String> =
        semp.table("Environments").unwrap_or_default().into_iter().filter_map(|r| r.into_iter().next()).collect();
    let c = evidence::collect(root, &semp);
    vcrm::build(p, &c.records, fp, &envs).rows
}

/// Failing tests of the task's items whose failure text is a setup error
/// (SYR-029): they crashed before reaching a check, so they do not count.
fn setup_crashes(root: &Path, t_items: &[&Item], records: &[evidence::Record]) -> Result<Vec<String>, String> {
    let extra = Plan::load(root).map_err(|e| e.to_string())?.red_check_patterns().map_err(|e| e.to_string())?;
    let mut out: Vec<String> = Vec::new();
    for r in records {
        if r.kind != evidence::Kind::Verdict
            || r.result != Some(evidence::Verdict::Fail)
            || !t_items.iter().any(|i| i.id.raw == r.item)
        {
            continue;
        }
        let Some(line) = r.failure.as_deref().and_then(|f| evidence::setup_error(f, &extra)) else { continue };
        let src = r.source.as_deref().unwrap_or("?");
        let name = src.split_once(": ").map_or(src, |(_, n)| n);
        let msg = format!("red check: {name} fails in setup, not at a check: {line}; fix the test's setup");
        if !out.contains(&msg) {
            out.push(msg);
        }
    }
    Ok(out)
}

/// The red check without a red-base (spec 9.3): the tests must fail on the tree
/// as it stands, before the task's implementation exists.
fn red_check_current(root: &Path, p: &Project, t_items: &[&Item]) -> Result<Vec<String>, String> {
    let mut fail = Vec::new();
    let test = gate::run(root, "test")?;
    if let Some(u) = &test.unstamped {
        fail.push(format!("gate test: {u}"));
    }
    let semp = Plan::load(root).unwrap_or_else(|_| Plan::parse(""));
    let setup = setup_crashes(root, t_items, &evidence::collect(root, &semp).records)?;
    if !setup.is_empty() {
        fail.extend(setup);
        return Ok(fail);
    }
    let rows = rows_for(root, p, test.fingerprint.as_deref());
    for i in t_items {
        match rows.iter().find(|r| r.id == i.id.raw).map(|r| r.status) {
            Some(Status::Failed) => {}
            Some(Status::Satisfied) => fail.push(format!(
                "red check: the tests for {} pass before implementation, so they do not test its criteria",
                i.id
            )),
            _ => fail.push(format!("red check: no failing test result names {}; the tests must run and fail", i.id)),
        }
    }
    Ok(fail)
}

/// CHG-034 (SYR-027): the red check of a task naming `red-base: <commit>`, for
/// code that shipped before its tests. The current tree with the task's owned
/// product files taken from that commit (absent there: removed) is exported and
/// the `test` gate run on the clean copy, sandboxed as any gate run (TSK-041);
/// each item's tests must fail there, and pass on the current tree through a
/// clean `test` run. The base results are never evidence: they judged code
/// that is not the current code (STR-008). Every verdict for an item must
/// fail at the base, not just one: a vacuous sibling test that passes there
/// would otherwise slip through behind a failing one.
fn red_check_base(
    root: &Path,
    p: &Project,
    t: &Item,
    cfg: &Config,
    t_items: &[&Item],
    base: &str,
) -> Result<Vec<String>, String> {
    let mut fail = Vec::new();
    // Owned product files only: the plan's test paths are the writer's to
    // change, never rolled back with the code.
    let tree = git::snapshot(root, SNAP_EXCLUDES)?;
    let product: Vec<PathBuf> = {
        let owned = owns(t);
        // Paths owned in the current snapshot or at the base: a file deleted
        // or renamed since the base is restored from it too.
        let mut files: Vec<PathBuf> = git::files_at(root, &tree, ".")
            .into_iter()
            .chain(git::files_at(root, base, "."))
            .filter(|f| matches_any(f, &owned))
            .collect();
        files.sort();
        files.dedup();
        files.retain(|f| !matches_any(f, &cfg.test_paths));
        files
    };
    let red = git::tree_at(root, &tree, base, &product)?;
    let run = gate::run_red(root, "test", &red)?;
    if let Some(u) = &run.unstamped {
        fail.push(format!("gate test at red-base {base}: {u}"));
    } else {
        if run.records.is_empty() {
            fail.push(format!(
                "gate test at red-base {base} produced no test results:\n{}",
                tail(&run.output, FEEDBACK_LINES)
            ));
        }
        fail.extend(setup_crashes(root, t_items, &run.records)?);
        for i in t_items {
            let mine: Vec<&evidence::Record> =
                run.records.iter().filter(|r| r.kind == evidence::Kind::Verdict && r.item == i.id.raw).collect();
            if mine.iter().any(|r| r.result != Some(evidence::Verdict::Fail)) {
                fail.push(format!(
                    "red check: the tests for {} do not fail at red-base {base}, so they do not test its criteria",
                    i.id
                ));
            } else if mine.is_empty() {
                fail.push(format!(
                    "red check: no failing test result names {} at red-base {base}; the tests must run and fail there",
                    i.id
                ));
            }
        }
    }
    if run.unstamped.is_some() {
        return Ok(fail);
    }
    // The tests must pass on the current tree: the code they test has shipped.
    let now = gate::run_clean(root, "test")?;
    if let Some(u) = &now.unstamped {
        fail.push(format!("gate test: {u}"));
    }
    let rows = rows_for(root, p, now.fingerprint.as_deref());
    for i in t_items {
        if rows.iter().find(|r| r.id == i.id.raw).map(|r| r.status) != Some(Status::Satisfied) {
            fail.push(format!(
                "red check: the tests for {} must pass on the current tree; the code they test has shipped",
                i.id
            ));
        }
    }
    Ok(fail)
}

fn verify_writer(
    root: &Path,
    p: &Project,
    cfg: &Config,
    t: &Item,
    st: &mut TaskState,
    kept: &[PathBuf],
    msgs: &mut Vec<String>,
) -> Result<Vec<String>, String> {
    let items: Vec<&Item> = task_items(p, t);
    let mut fail = Vec::new();
    let tests: Vec<PathBuf> =
        git::ls_files(root).unwrap_or_default().into_iter().filter(|f| matches_any(f, &cfg.test_paths)).collect();
    // A test names an item in its file name or a test name; a name with
    // several IDs counts for none.
    let names: Vec<String> =
        tests.iter().flat_map(|f| test_names(f, &std::fs::read_to_string(root.join(f)).unwrap_or_default())).collect();
    let t_items: Vec<&Item> = items.into_iter().filter(|i| needs_tests(i)).collect();
    // Red-base errors come first, whatever else fails (SYR-033).
    let red_base = match t.get("red-base").map(str::trim) {
        Some("") => {
            fail.push("red-base is empty; name a commit or remove the line".to_owned());
            None
        }
        Some(base) => match git::is_ancestor(root, base) {
            Ok(true) => Some(base),
            Ok(false) => {
                fail.push(format!("red-base {base} is not an ancestor of HEAD"));
                None
            }
            Err(e) => {
                fail.push(e);
                None
            }
        },
        None => None,
    };
    let red_base_bad = !fail.is_empty();
    for i in &t_items {
        if !names.iter().any(|n| evidence::ids_in_test_name(n) == [i.id.raw.clone()]) {
            fail.push(format!(
                "no test names {}; name at least one test with the ID, e.g. test_{}_{}",
                i.id, i.id.prefix, i.id.num
            ));
        }
    }
    let fast = gate::run(root, "fast")?;
    if let Some(f) = gate_failure(&fast, "fast") {
        fail.push(format!("tests must pass lint and type checks: {f}"));
    }
    if fail.is_empty() {
        // CHG-034 (SYR-027): a task naming `red-base: <commit>` shipped its
        // code before its tests, so the red check judges the tests against the
        // code before it shipped; without it, against the tree as it stands.
        match red_base {
            Some(base) => fail.extend(red_check_base(root, p, t, cfg, &t_items, base)?),
            None if !red_base_bad => fail.extend(red_check_current(root, p, &t_items)?),
            None => {}
        }
    }
    let mut lock: Vec<PathBuf> = kept.iter().filter(|k| matches_any(k, &cfg.test_paths)).cloned().collect();
    if let Some(start) = &st.start_tree {
        match git::snapshot(root, SNAP_EXCLUDES).and_then(|now| git::changed(root, start, &now)) {
            Ok(changed) => {
                for c in changed {
                    if matches_any(&c, &cfg.test_paths) && !lock.contains(&c) {
                        lock.push(c);
                    }
                }
            }
            Err(e) => fail.push(e),
        }
    }
    let to_lock: Vec<(String, String)> =
        lock.iter().filter_map(|l| git::blob_hash(root, l).map(|h| (l.display().to_string(), h))).collect();
    if fail.is_empty() && to_lock.is_empty() && !t_items.is_empty() {
        let ids: Vec<String> = t_items.iter().map(|i| i.id.raw.clone()).collect();
        fail.push(format!("no test file was written in this task for {}", ids.join(", ")));
    }
    if fail.is_empty() {
        let n_locked = to_lock.len();
        for (p, h) in to_lock {
            st.locked.insert(p, h);
        }
        st.locked_tree = Some(git::snapshot(root, SNAP_EXCLUDES)?);
        let ids: Vec<String> = t_items.iter().map(|i| i.id.raw.clone()).collect();
        if let Some(c) = git::commit(root, &lock, &format!("test({}): tests for {}", st.task, ids.join(", ")))? {
            msgs.push(format!("committed tests {}", &c[..c.len().min(10)]));
        }
        msgs.push(format!("locked {} test file(s)", n_locked));
        st.phase = Phase::Implementer;
        st.feedback.clear();
    } else {
        st.writer_failures += 1;
        st.feedback = fail.clone();
        if st.writer_failures >= 2 {
            st.phase = Phase::Blocked;
            st.reason = Some(format!("test writer failed twice: {}", fail.join("; ")));
        }
    }
    Ok(fail)
}

fn verify_implementer(
    root: &Path,
    p: &Project,
    t: &Item,
    items: &[Item],
    st: &mut TaskState,
    kept: &[PathBuf],
    msgs: &mut Vec<String>,
) -> Result<Vec<String>, String> {
    let mut fail = Vec::new();
    let full = gate::run_clean(root, "full")?;
    st.verified = None;
    if let Some(f) = gate_failure(&full, "full") {
        fail.push(f);
    } else {
        st.verified = full.fingerprint.clone();
    }
    let rows = rows_for(root, p, full.fingerprint.as_deref());
    for i in items.iter().filter(|i| i.get("verify").is_some()) {
        match rows.iter().find(|r| r.id == i.id.raw) {
            Some(r) if r.status == Status::Satisfied => {}
            Some(r) => {
                let detail: Vec<String> = r.methods.iter().flat_map(|m| m.detail.clone()).collect();
                fail.push(format!("{} is {}: {}", i.id, r.status.label(), detail.join("; ")));
            }
            None => fail.push(format!("{} has no verification row", i.id)),
        }
    }
    if fail.is_empty() {
        let cfg = Plan::load(root).map(|pl| Config::from_plan(&pl));
        if let Err(e) = &cfg {
            fail.push(format!("{PLAN_FILE} cannot be loaded: {e}"));
        }
    }
    if fail.is_empty() {
        let cfg = Plan::load(root).map(|pl| Config::from_plan(&pl));
        let test_paths = cfg.as_ref().map(|c| c.test_paths.clone()).unwrap_or_default();
        let owns_t = owns(t);
        // The task's changed product code so far, not only this session's, so a
        // retry cannot slip a surviving mutant through unchanged code.
        let paths: Vec<PathBuf> = match &st.start_tree {
            Some(start) => git::snapshot(root, SNAP_EXCLUDES)
                .and_then(|now| git::changed(root, start, &now))
                .unwrap_or_else(|_| kept.to_vec()),
            None => kept.to_vec(),
        };
        let product: Vec<String> = paths
            .iter()
            .filter(|k| matches_any(k, &owns_t) && !matches_any(k, &test_paths))
            .map(|k| k.display().to_string())
            .collect();
        let scope = cfg.as_ref().ok().and_then(|c| c.mutation_scope.as_deref());
        if !product.is_empty() && items.iter().any(|i| needs_mutation(scope, i, &product)) {
            let mut args: Vec<&std::ffi::OsStr> = vec!["mutate".as_ref()];
            args.extend(product.iter().map(|s| std::ffi::OsStr::new(s.as_str())));
            // se's gate lock is the one thing under `se/` the mutation run
            // itself touches (SYR-031); anything else it changes is tampering.
            let watch = gate::Watch::take(root, &[root.join(gate::GATE_LOCK)]);
            let out = gate::run_mutate(root, &args);
            let tampered = watch.check_and_restore();
            let out = out?;
            let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
            match out.status.code() {
                _ if tampered => fail.push("tampering: the mutation run changed files outside its build output".into()),
                Some(0) => msgs.push("mutation testing passed".into()),
                Some(3) => {
                    st.phase = Phase::Blocked;
                    st.reason = Some(
                        "key, critical or mutation-scope items need mutation testing; configure `se/gate mutate`"
                            .into(),
                    );
                    return Ok(vec![st.reason.clone().unwrap()]);
                }
                _ => fail.push(format!("surviving mutants:\n{}", tail(&text, FEEDBACK_LINES))),
            }
        }
    }
    if fail.is_empty() {
        st.feedback.clear();
        let cfg = Plan::load(root).map(|pl| Config::from_plan(&pl));
        // The task's changes since it started, not only this session's work, so
        // no rule below can be dodged by splitting a change over sessions. A
        // git failure falls back to what this session kept, as the mutation
        // check above does.
        let changed: Vec<PathBuf> = match &st.start_tree {
            Some(start) => git::snapshot(root, SNAP_EXCLUDES)
                .and_then(|now| git::changed(root, start, &now))
                .unwrap_or_else(|_| kept.to_vec()),
            None => Vec::new(),
        };
        let touched_tests = || {
            let Ok(cfg) = &cfg else { return false };
            changed.iter().any(|p| matches_any(p, &cfg.test_paths))
        };
        // SYR-026: any change outside the plan's test paths and `se/` is product
        // code, so the task is reviewed whatever its items' key, critical or
        // existing marks; TSK-042 shipped its code untested and unreviewed
        // because no item carried one of those marks.
        let code_changed = || {
            let Ok(cfg) = &cfg else { return false };
            changed.iter().any(|p| !matches_any(p, &cfg.test_paths) && !p.starts_with(SE_DIR))
        };
        let review_all = cfg.as_ref().is_ok_and(|c| c.review_all);
        let review =
            items.iter().any(is_key) || (review_all && (!st.locked.is_empty() || touched_tests())) || code_changed();
        st.phase = if review { Phase::Review } else { Phase::Done };
        if st.phase == Phase::Review && ledger_has(root, &review_key(root, t, items)?) {
            msgs.push("unchanged since a passed review; review skipped".into());
            st.phase = Phase::Done;
        }
    } else {
        impl_failed(st, &fail);
    }
    Ok(fail)
}

fn impl_failed(st: &mut TaskState, fail: &[String]) {
    st.impl_failures += 1;
    st.feedback = fail.to_vec();
    if st.escalated {
        st.phase = Phase::Blocked;
        st.reason = Some(format!("implementer failed after escalation: {}", fail.join("; ")));
    } else {
        st.escalated = true;
        st.phase = Phase::Implementer;
    }
}

/// What a review covers: the code tree and the task's items as written.
fn review_key(root: &Path, t: &Item, items: &[Item]) -> Result<String, String> {
    let code = git::fingerprint(root)?;
    let text: String = items.iter().map(crate::item::render_item).collect::<Vec<_>>().join("\n");
    Ok(format!("{}:{code}:{:x}", t.id, fxhash(&text)))
}

/// Stable 64-bit FNV-1a; only needs to detect change, not resist attack.
fn fxhash(s: &str) -> u64 {
    s.bytes().fold(0xcbf29ce484222325, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

fn ledger_has(root: &Path, key: &str) -> bool {
    std::fs::read_to_string(root.join(LEDGER_FILE))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .any(|v| v["key"] == key && v["verdict"] != "fail")
}

fn verify_review(
    root: &Path,
    t: &Item,
    st: &mut TaskState,
    output: Option<&str>,
    msgs: &mut Vec<String>,
    ledger: &mut Option<String>,
) -> Result<Vec<String>, String> {
    let out = output.unwrap_or("");
    // RT-8: the verdict is the review's own final message, so it must carry
    // exactly one `VERDICT` line; two or more leave it ambiguous which one the
    // assessor meant, and one of them may have come from a file it read.
    let found: Vec<String> = VERDICT.captures_iter(out).map(|c| c[1].to_owned()).collect();
    let v = match found.as_slice() {
        [v] => v.clone(),
        found => {
            st.review_failures += 1;
            let f = if found.is_empty() {
                "assessor output has no `VERDICT: pass | pass-with-actions | fail` line".to_owned()
            } else {
                format!(
                    "assessor output has {} `VERDICT` lines; it must end with exactly one `VERDICT: pass | pass-with-actions | fail` line",
                    found.len()
                )
            };
            if st.review_failures >= 2 {
                st.phase = Phase::Blocked;
                st.reason = Some(f.clone());
            }
            return Ok(vec![f]);
        }
    };
    let p = Project::load(root).map_err(|e| e.to_string())?;
    let items: Vec<Item> = task_items(&p, t).into_iter().cloned().collect();
    let key = review_key(root, t, &items)?;
    *ledger = Some(json!({"task": t.id.raw, "key": key, "verdict": v}).to_string());
    msgs.push(format!("review verdict: {v}"));
    if v == "fail" {
        let f = format!("review failed:\n{}", tail(out, FEEDBACK_LINES));
        impl_failed(st, std::slice::from_ref(&f));
        return Ok(vec![f]);
    }
    st.phase = Phase::Done;
    Ok(vec![])
}

fn write_ledger(root: &Path, line: &str) -> Result<(), String> {
    let path = root.join(LEDGER_FILE);
    std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    let prev = std::fs::read_to_string(&path).unwrap_or_default();
    std::fs::write(&path, format!("{prev}{line}\n")).map_err(|e| e.to_string())
}

fn finish(
    root: &Path,
    t: &Item,
    st: &mut TaskState,
    msgs: &mut Vec<String>,
    ledger: Option<&str>,
) -> Result<(), String> {
    if let Some(v) = &st.verified
        && git::fingerprint(root)? != *v
    {
        return Err("the working tree diverged from the tree that passed the verifying gate; not committed".into());
    }
    if let Some(line) = ledger {
        write_ledger(root, line)?;
    }
    let p = Project::load(root).map_err(|e| e.to_string())?;
    set_status(&p, &t.id, "done")?;
    let prog = root.join(PROGRESS_FILE);
    let prev = std::fs::read_to_string(&prog).unwrap_or_default();
    std::fs::write(&prog, format!("{prev}- {} done: {}\n", t.id, t.title)).map_err(|e| e.to_string())?;
    let now = git::snapshot(root, SNAP_EXCLUDES)?;
    let mut paths = match &st.start_tree {
        Some(s) => git::changed(root, s, &now)?,
        None => vec![],
    };
    for f in [PathBuf::from(PROGRESS_FILE), t.file.clone(), PathBuf::from(LEDGER_FILE)] {
        if root.join(&f).exists() && !paths.contains(&f) {
            paths.push(f);
        }
    }
    if st.dedicated {
        let msg = format!("feat({}): {}", t.id, t.title);
        if let Some(c) = git::commit_from(root, &paths, &msg, st.verified.as_deref())? {
            msgs.push(format!("committed {}", &c[..c.len().min(10)]));
        }
    } else {
        // The run goes on to other tasks: hold the commit until it stops, so
        // it is taken over a tree no further session is changing.
        st.pending = Some(paths.iter().map(|p| p.display().to_string()).collect());
        msgs.push(format!("task done; feat({}) is committed when the run stops", t.id));
    }
    Ok(())
}

/// Lands the `feat` commit a finished task's run held back: the run that
/// stops commits it (`flush_pending`), and so does the owner reopening the
/// work a change invalidates, before the task starts over (CHG-052).
pub(crate) fn commit_pending(root: &Path, t: &Item, st: &mut TaskState) -> Result<(), String> {
    let Some(paths) = st.pending.take() else { return Ok(()) };
    let ps: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
    // Commit the code tree that passed the verifying gate, not whatever
    // the working tree holds now.
    if let Some(c) = git::commit_from(root, &ps, &format!("feat({}): {}", t.id, t.title), st.verified.as_deref())? {
        st.log.push(format!("committed {}", &c[..c.len().min(10)]));
    }
    Ok(())
}

/// Commits the tasks an open-ended run finished but whose `feat` commit it
/// held back. A run stops when `step` answers done, wait or blocked; a run
/// killed before that leaves the pending paths in the task state, and the
/// next run commits them here, so no finished work stays uncommitted.
fn flush_pending(root: &Path, p: &Project) -> Result<(), String> {
    let mut tasks: Vec<&Item> = p.items().filter(|i| i.id.prefix == "TSK" && !i.is_retired()).collect();
    tasks.sort_by(|a, b| a.id.cmp(&b.id));
    for t in tasks {
        let Some(mut st) = load_state(root, &t.id.raw) else { continue };
        if st.pending.is_none() {
            continue;
        }
        commit_pending(root, t, &mut st)?;
        save_state(root, &st)?;
    }
    Ok(())
}

/// The brief a role would get for a task now, without starting a run.
pub fn brief(root: &Path, id: &Id, role: Role) -> Result<String, String> {
    let p = Project::load(root).map_err(|e| e.to_string())?;
    let t = p.get(id).filter(|i| i.id.prefix == "TSK").ok_or_else(|| format!("{id} is not a task"))?;
    let cfg = Config::from_plan(&Plan::load(root).map_err(|e| e.to_string())?);
    let st = load_state(root, &t.id.raw).unwrap_or_else(|| TaskState::new(&t.id.raw, Phase::Writer));
    let allow: Vec<String> = match role {
        Role::TestEngineer => cfg.test_paths.iter().cloned().chain(owns(t)).collect(),
        Role::Implementer => owns(t),
        Role::Assessor => vec![],
    };
    Ok(compile_brief(&p, t, role, &st, &cfg, &allow))
}

/// The location `p` points at, relative to `canon_root`: its longest existing
/// prefix canonicalised, with the remaining components appended. Symlinks in
/// the path are resolved, so a path through a symlinked directory lands
/// somewhere other than its lexical location; `None` when it leaves the
/// project.
pub(crate) fn resolved_within(canon_root: &Path, p: &Path) -> Option<PathBuf> {
    let mut prefix = p.to_path_buf();
    let mut tail = PathBuf::new();
    while !prefix.as_os_str().is_empty() {
        if let Ok(c) = prefix.canonicalize() {
            return c.join(tail).strip_prefix(canon_root).ok().map(|r| r.to_path_buf());
        }
        let name = prefix.file_name()?.to_os_string();
        prefix.pop();
        tail = PathBuf::from(name).join(tail);
    }
    None
}

/// Whether the current session of `run_id` may write `path` (absolute or
/// relative to the root). The harness calls this to refuse writes early;
/// `report` enforces the same rule regardless.
pub fn allowed_write(root: &Path, run_id: &str, path: &str) -> Result<(), String> {
    let task = run_id.split('/').next().unwrap_or_default();
    let st = load_state(root, task).ok_or_else(|| format!("no state for {task}"))?;
    let run = st.run.filter(|r| r.id == run_id).ok_or_else(|| format!("{run_id} is not a running session"))?;
    let deny = Config::from_plan(&Plan::load(root).map_err(|e| e.to_string())?).deny();
    let p = Path::new(path);
    let canon_root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    // The path's lexical location inside the project, symlinks unresolved, and
    // the absolute path it names.
    let (rel, abs) = if p.is_absolute() {
        let rel = p
            .strip_prefix(root)
            .or_else(|_| p.strip_prefix(&canon_root))
            .map(|r| r.to_path_buf())
            .map_err(|_| format!("{path} is outside the project; write only inside it"))?;
        (rel, p.to_path_buf())
    } else {
        let rel = PathBuf::from(path.trim_start_matches("./"));
        (rel.clone(), canon_root.join(&rel))
    };
    if rel.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
        return Err(format!("{path}: '..' is not allowed in paths"));
    }
    // RT-9: resolve symlinks on the longest existing prefix of every path, so a
    // session cannot reach a place it may not write through a symlinked
    // directory. The resolved location must stay inside the project and be the
    // path's own lexical location.
    let Some(resolved) = resolved_within(&canon_root, &abs) else {
        return Err(format!("{path} resolves outside the project; write only inside it"));
    };
    if resolved != rel {
        return Err(format!(
            "{path} goes through a symlink and resolves to {}; write the resolved path itself, symlinks are refused",
            resolved.display()
        ));
    }
    if matches_any(&rel, &deny) {
        return Err(format!(
            "{} is protected (plan, gate, toolchain or locked); it cannot be changed in this session",
            rel.display()
        ));
    }
    // A locked test may change only under a CHG the owner approved and
    // committed before this session began; `report` keeps the same rule, so a
    // record the session wrote itself never counts (STR-002).
    let authorised = st.locked.contains_key(&rel.display().to_string())
        && crate::change::approves_path_at(root, &run.snapshot, &rel.display().to_string());
    if st.locked.contains_key(&rel.display().to_string()) && !authorised {
        return Err(format!("{} is a locked test; tests cannot change after they are accepted", rel.display()));
    }
    if !authorised && !matches_any(&rel, &run.write_allow) {
        let allow =
            if run.write_allow.is_empty() { "nothing (read-only role)".to_owned() } else { run.write_allow.join(", ") };
        return Err(format!("{} is outside this session's write allowlist: {allow}", rel.display()));
    }
    Ok(())
}

/// The session `SE_ACTION` names, if the state still shows it running, with
/// the tree as it stands (CHG-030) minus what that gate run itself changes
/// (SYR-031): the session's own run directory, the mode's results and se's
/// gate lock. `se gate` watches the tree while a session runs it: nothing
/// else may change then, `se/` included.
pub(crate) fn gate_watch(root: &Path, mode: &str) -> Option<(String, String)> {
    let file = std::env::var("SE_ACTION").ok()?;
    let action: Value = serde_json::from_str(&std::fs::read_to_string(&file).ok()?).ok()?;
    let run_id = action["run_id"].as_str()?.to_owned();
    let task = run_id.split('/').next().unwrap_or_default();
    let st = load_state(root, task)?;
    st.run.as_ref().filter(|r| r.id == run_id)?;
    let tree = gate_tree(root, &run_id, mode).ok()?;
    Some((run_id, tree))
}

/// The tree a gate run in `mode` under session `run_id` is judged against:
/// everything but the paths the run itself changes while the gate runs —
/// [`gate::gate_excluded`] is that list, shared with the watch, so what the
/// one leaves out the other does too (SYR-031, CHG-041).
fn gate_tree(root: &Path, run_id: &str, mode: &str) -> Result<String, String> {
    let excluded = gate::gate_excluded(Some(run_id), mode);
    let excludes: Vec<&str> = excluded.iter().map(String::as_str).collect();
    git::snapshot(root, &excludes)
}

/// Records that the tree changed while gate `mode` ran under the session
/// `gate_watch` returned (CHG-030): `report` then fails that session as
/// tampering, so its work is not accepted. Only changes code run at gate
/// time could have made count (SYR-031).
pub(crate) fn note_gate_tamper(
    root: &Path,
    watched: Option<(String, String)>,
    mode: &str,
    tampered: bool,
) -> Result<(), String> {
    let Some((run_id, tree)) = watched else { return Ok(()) };
    if !tampered && gate_tree(root, &run_id, mode)? == tree {
        return Ok(());
    }
    let task = run_id.split('/').next().unwrap_or_default();
    if let Some(mut st) = load_state(root, task)
        && let Some(r) = st.run.as_mut().filter(|r| r.id == run_id && !r.tampered.contains(&mode.to_owned()))
    {
        r.tampered.push(mode.to_owned());
        save_state(root, &st)?;
    }
    Ok(())
}
