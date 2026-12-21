//! Headless executor (`se run`, spec 9.7): the step/report loop driving any
//! agent CLI through a launch template. The harness only has to take a prompt,
//! run in a directory and exit; everything that decides correctness happens in
//! `runner::report`.

use crate::runner::{self, RUNS_DIR};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Template {
    pub command: Vec<String>,
    #[serde(default)]
    pub model_args: Vec<String>,
    #[serde(default)]
    pub list_tools: Vec<String>,
    #[serde(default)]
    pub provided_tools: Vec<String>,
    #[serde(default)]
    pub denies_shell: bool,
    /// Prefix for a sandbox, e.g. ["bwrap", ...]; recommended when the harness cannot deny shell.
    #[serde(default)]
    pub wrap: Vec<String>,
    /// Output format: `stream-json` (usage and the final message parsed from
    /// it) or anything else (the raw transcript). A template that declares no
    /// format and offers no tools is a plain harness: its whole stdout is the
    /// agent's final message, the one transcript a verdict may be read from.
    /// A plain harness must give the agent no file access of its own: no
    /// tool to read or write files, since file content could then steer the
    /// verdict, and the final message is all se can trust.
    #[serde(default)]
    pub output: String,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub tiers: BTreeMap<String, Models>,
}

/// One model, or an ordered list of models, for a tier.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Models {
    One(String),
    Many(Vec<String>),
}

impl Models {
    fn to_vec(&self) -> Vec<String> {
        match self {
            Models::One(m) => vec![m.clone()],
            Models::Many(v) => v.clone(),
        }
    }
}

/// Tier name to its models, in preference order.
pub type Tiers = BTreeMap<String, Vec<String>>;

fn config_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
}

/// The user's global se configuration directory.
pub fn global_config_dir() -> Option<PathBuf> {
    config_dir().map(|d| d.join("se"))
}

/// Project-local tier mapping, kept out of version control.
pub const PROJECT_TIERS: &str = ".se/tiers.toml";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TierFile {
    #[serde(default)]
    tiers: BTreeMap<String, Models>,
}

/// Tier-to-model mappings from configuration outside the project's work products:
/// `tiers.toml` in `global` first, then the project's untracked `.se/tiers.toml`
/// over it. A tracked project file is refused, since it would put model names
/// into the project.
pub fn load_tiers(root: &Path, global: Option<&Path>) -> Result<Tiers, String> {
    let mut out = Tiers::new();
    let project = root.join(PROJECT_TIERS);
    if crate::git::is_tracked(root, Path::new(PROJECT_TIERS)) {
        return Err(format!(
            "{PROJECT_TIERS} is tracked by git; untrack it or move the mapping to the global tiers.toml so model names stay out of the project"
        ));
    }
    for file in global.map(|g| g.join("tiers.toml")).into_iter().chain([project]) {
        let Ok(src) = std::fs::read_to_string(&file) else { continue };
        let f: TierFile = toml::from_str(&src).map_err(|e| format!("{}: {e}", file.display()))?;
        out.extend(f.tiers.into_iter().map(|(k, v)| (k, v.to_vec())));
    }
    Ok(out)
}

const BUILTIN: &[(&str, &str)] = &[("maki", include_str!("../../../knowledge/harnesses/maki.toml"))];

impl Template {
    /// The built-in template for `name`, with fields from the user's override file replacing it.
    pub fn load(name: &str, file: Option<&Path>) -> Result<Template, String> {
        let base = match file {
            Some(f) => std::fs::read_to_string(f).map_err(|e| format!("{}: {e}", f.display()))?,
            None => BUILTIN
                .iter()
                .find(|b| b.0 == name)
                .map(|b| b.1.to_owned())
                .ok_or_else(|| format!("no built-in harness '{name}'; pass --harness-file"))?,
        };
        let mut value: toml::Table = toml::from_str(&base).map_err(|e| format!("harness template: {e}"))?;
        if file.is_none()
            && let Some(over) = global_config_dir().map(|d| d.join("harnesses").join(format!("{name}.toml")))
            && let Ok(src) = std::fs::read_to_string(&over)
        {
            let o: toml::Table = toml::from_str(&src).map_err(|e| format!("{}: {e}", over.display()))?;
            for (k, v) in o {
                match (value.get_mut(&k), v) {
                    (Some(toml::Value::Table(t)), toml::Value::Table(n)) => t.extend(n),
                    (_, v) => {
                        value.insert(k, v);
                    }
                }
            }
        }
        toml::Value::Table(value).try_into().map_err(|e: toml::de::Error| format!("harness template: {e}"))
    }
}

pub struct Options {
    pub task: Option<crate::item::Id>,
    pub max_sessions: u32,
    pub timeout: Duration,
    /// Extra tier mappings from the command line.
    pub tiers: Tiers,
}

fn fill(s: &str, vars: &BTreeMap<&str, String>) -> String {
    vars.iter().fold(s.to_owned(), |acc, (k, v)| acc.replace(&format!("{{{k}}}"), v))
}

fn harness_tools(t: &Template, root: &Path) -> Vec<String> {
    let Some((prog, args)) = t.list_tools.split_first() else { return vec![] };
    Command::new(prog)
        .args(args)
        .current_dir(root)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| {
            String::from_utf8_lossy(&o.stdout).lines().map(|l| l.trim().to_owned()).filter(|l| !l.is_empty()).collect()
        })
        .unwrap_or_default()
}

/// Path of the running se. When a gate rebuilds se itself the file is replaced and the
/// kernel reports the old path with a ` (deleted)` suffix, which would not start.
fn se_bin() -> String {
    std::env::current_exe()
        .map(|p| p.display().to_string().trim_end_matches(" (deleted)").to_owned())
        .unwrap_or_else(|_| "se".into())
}

fn candidates(t: &Template, opts: &Options, tier: &str) -> Vec<String> {
    opts.tiers.get(tier).cloned().or_else(|| t.tiers.get(tier).map(Models::to_vec)).unwrap_or_default()
}

/// Models used so far by the author sessions (every role but the assessor) of a task.
fn author_models(root: &Path, task: &str) -> Result<Vec<String>, String> {
    let mut used = vec![];
    for e in std::fs::read_dir(root.join(RUNS_DIR).join(task)).into_iter().flatten().flatten() {
        let Some(a) = std::fs::read_to_string(e.path().join("action.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        else {
            continue;
        };
        if a["role"] == "assessor" {
            continue;
        }
        match std::fs::read_to_string(e.path().join("model")).map(|m| m.trim().to_owned()) {
            Ok(m) if !m.is_empty() => used.push(m),
            _ => {
                return Err(format!(
                    "{task}: a {} session ran with no model mapping, so a reviewer's independence cannot be shown; map its tier",
                    a["role"].as_str().unwrap_or("author")
                ));
            }
        }
    }
    Ok(used)
}

/// The model for a session. A reviewer takes the first model of its tier that no author
/// session of the task used; with none left, or no mapping, the session is refused.
fn choose_model(root: &Path, action: &Value, cands: &[String]) -> Result<Option<String>, String> {
    if action["distinct_from"].is_null() {
        return Ok(cands.first().cloned());
    }
    let task = action["task"].as_str().unwrap_or_default();
    let tier = action["tier"].as_str().unwrap_or("strong");
    if cands.is_empty() {
        return Err(format!("tier '{tier}' has no model mapping; a reviewer needs one"));
    }
    let used = author_models(root, task)?;
    cands.iter().find(|m| !used.contains(m)).cloned().map(Some).ok_or_else(|| {
        format!("{task}: every model in tier '{tier}' was used by an author session; add another model to the tier")
    })
}

pub struct Session {
    pub exit: Option<i32>,
    pub timed_out: bool,
    pub final_text: String,
    /// The harness could not start the session (rate or usage limit): no turn ran.
    pub unavailable: bool,
}

/// Runs one spawn action through the template.
pub fn run_session(
    root: &Path,
    t: &Template,
    action: &Value,
    opts: &Options,
    skip: &[String],
    log: &mut dyn Write,
) -> Result<Session, String> {
    // RT-8: the verdict is read from the session's final message, so an
    // assessor may run only on a harness that isolates it. stream-json does;
    // the one other safe shape is a plain harness that declares no output
    // format and offers no tools, whose whole stdout is the agent's message.
    // Anything else can put a `VERDICT` line from a file the assessor read
    // into the transcript, where it would win the review, so the session is
    // refused before it runs.
    let plain = t.output.is_empty() && t.list_tools.is_empty() && t.provided_tools.is_empty();
    if action["role"] == "assessor" && t.output != "stream-json" && !plain {
        return Err(format!(
            "the assessor session is refused: the harness output is {} rather than stream-json, so a `VERDICT` line from a file the assessor read could win the verdict",
            if t.output.is_empty() { "undeclared".to_owned() } else { format!("'{}'", t.output) }
        ));
    }
    let run_id = action["run_id"].as_str().ok_or("spawn without run_id")?;
    let dir = root.join(RUNS_DIR).join(run_id);
    let action_file = dir.join("action.json");
    std::fs::write(&action_file, action.to_string()).map_err(|e| e.to_string())?;
    let read = |k: &str| -> Result<String, String> {
        let p = action[k].as_str().ok_or_else(|| format!("spawn without {k}"))?;
        std::fs::read_to_string(root.join(p)).map_err(|e| format!("{p}: {e}"))
    };
    let tools: Vec<String> =
        action["tools"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_owned)).collect();
    let disallowed: Vec<String> =
        harness_tools(t, root).into_iter().filter(|h| !tools.contains(h) && !t.provided_tools.contains(h)).collect();
    if !t.denies_shell && t.wrap.is_empty() {
        let _ = writeln!(
            log,
            "warning: harness cannot deny shell and has no `wrap` sandbox; side effects outside git are not undone"
        );
    }
    let tier = action["tier"].as_str().unwrap_or("medium");
    let all = candidates(t, opts, tier);
    let cands: Vec<String> = all.iter().filter(|m| !skip.contains(m)).cloned().collect();
    if cands.is_empty() && !all.is_empty() {
        return Err(format!("every model in tier '{tier}' is unavailable right now; run again later to resume"));
    }
    let model = choose_model(root, action, &cands)?;
    std::fs::write(dir.join("model"), model.as_deref().unwrap_or_default()).map_err(|e| e.to_string())?;
    if model.is_none() {
        let _ = writeln!(log, "note: tier '{tier}' has no model mapping; the harness default model is used");
    }
    let vars: BTreeMap<&str, String> = BTreeMap::from([
        ("run_id", run_id.to_owned()),
        ("prompt", read("prompt_path")?),
        ("brief", read("brief_path")?),
        ("max_turns", action["max_turns"].as_u64().unwrap_or(40).to_string()),
        ("disallowed_tools", disallowed.join(",")),
        ("tools", tools.join(",")),
        ("model", model.clone().unwrap_or_default()),
        ("action_file", action_file.display().to_string()),
        ("root", root.display().to_string()),
        ("se_bin", se_bin()),
    ]);
    let mut argv: Vec<String> = t.wrap.iter().chain(&t.command).map(|a| fill(a, &vars)).collect();
    if model.is_some() {
        argv.extend(t.model_args.iter().map(|a| fill(a, &vars)));
    }
    let (prog, args) = argv.split_first().ok_or("empty harness command")?;
    let transcript = dir.join("transcript.log");
    let out = std::fs::File::create(&transcript).map_err(|e| e.to_string())?;
    let err = out.try_clone().map_err(|e| e.to_string())?;
    let mut child = Command::new(prog)
        .args(args)
        .current_dir(root)
        .envs(t.env.iter().map(|(k, v)| (k.clone(), fill(v, &vars))))
        .env("SE_ROOT", root)
        .stdin(Stdio::piped())
        .stdout(out)
        .stderr(err)
        .spawn()
        .map_err(|e| format!("cannot start harness '{prog}': {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(vars["brief"].as_bytes());
    }
    let start = Instant::now();
    let (exit, timed_out) = loop {
        if let Some(s) = child.try_wait().map_err(|e| e.to_string())? {
            break (s.code(), false);
        }
        if start.elapsed() > opts.timeout {
            let _ = child.kill();
            let _ = child.wait();
            break (None, true);
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    let raw = std::fs::read_to_string(&transcript).unwrap_or_default();
    let final_text = if t.output == "stream-json" { parse_stream_json(&raw) } else { raw.clone() };
    std::fs::write(dir.join("final.txt"), &final_text).map_err(|e| e.to_string())?;
    let unavailable = t.output == "stream-json" && (refused_to_start(&raw) || (timed_out && stalled_on_provider(&raw)));
    Ok(Session { exit, timed_out, final_text, unavailable })
}

/// A stream-json transcript whose result is an error with no turn run: the provider refused
/// the session (rate or usage limit), which says nothing about the work.
fn refused_to_start(raw: &str) -> bool {
    raw.lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .rfind(|v| v["type"] == "result")
        .is_some_and(|r| r["is_error"] == true && r["num_turns"] == 0)
}

/// A session that timed out after only retrying a failing provider: no turn ever ran.
fn stalled_on_provider(raw: &str) -> bool {
    let types: Vec<Value> = raw.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).collect();
    types.iter().any(|v| v["subtype"] == "api_retry") && !types.iter().any(|v| v["type"] == "assistant")
}

/// Final text from a Claude-Code-style stream-json transcript.
pub fn parse_stream_json(raw: &str) -> String {
    let result = raw.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).rfind(|v| v["type"] == "result");
    result.and_then(|r| r["result"].as_str().map(str::to_owned)).unwrap_or_default()
}

/// The step/report loop. Returns the last action (`done`, `blocked` or `wait`).
pub fn run(root: &Path, t: &Template, opts: &Options, log: &mut dyn Write) -> Result<Value, String> {
    let mut skip: Vec<String> = vec![];
    for _ in 0..opts.max_sessions {
        let action = runner::step(root, opts.task.as_ref(), false)?;
        if action["action"] != "spawn" {
            let _ = writeln!(
                log,
                "{}: {}",
                action["action"].as_str().unwrap_or("?"),
                action["reason"].as_str().unwrap_or("")
            );
            return Ok(action);
        }
        if action["escalated"] == true {
            let task = action["task"].as_str().unwrap_or_default();
            let tier = action["tier"].as_str().unwrap_or("strong");
            let reviewer = action["reviewer_tier"].as_str().unwrap_or("strong");
            let (mine, theirs) = (candidates(t, opts, tier), candidates(t, opts, reviewer));
            let mut used = author_models(root, task).unwrap_or_default();
            used.extend(mine.first().cloned());
            if !mine.is_empty() && !theirs.is_empty() && theirs.iter().all(|m| used.contains(m)) {
                let reason = format!(
                    "escalating to tier '{tier}' would leave the reviewer no model of its own; add a model to tier '{reviewer}' or map the tiers apart"
                );
                runner::block(root, task, &reason)?;
                let _ = writeln!(log, "blocked: {reason}");
                return Ok(serde_json::json!({"schema": 1, "action": "blocked", "task": task, "reason": reason}));
            }
        }
        let run_id = action["run_id"].as_str().unwrap_or_default().to_owned();
        let _ = writeln!(log, "{run_id}: {} session (tier {})", action["role"].as_str().unwrap_or("?"), action["tier"]);
        let s = loop {
            let s = run_session(root, t, &action, opts, &skip, log)?;
            if !s.unavailable {
                break s;
            }
            let dir = root.join(RUNS_DIR).join(&run_id);
            let model = std::fs::read_to_string(dir.join("model")).unwrap_or_default().trim().to_owned();
            let _ = writeln!(
                log,
                "{run_id}: model '{model}' is unavailable (rate limited); trying the next model in the tier"
            );
            skip.push(model);
        };
        if s.timed_out {
            let _ = writeln!(log, "{run_id}: session timed out after {} s", opts.timeout.as_secs());
        }
        let r = runner::report(root, &run_id, Some(&s.final_text))?;
        for m in r["messages"].as_array().into_iter().flatten().chain(r["failures"].as_array().into_iter().flatten()) {
            let _ = writeln!(log, "  {}", m.as_str().unwrap_or_default().lines().next().unwrap_or_default());
        }
        let _ = writeln!(log, "  -> {}", r["phase"].as_str().unwrap_or("?"));
        if opts.task.is_some() && matches!(r["phase"].as_str(), Some("done" | "blocked")) {
            return Ok(
                serde_json::json!({"schema": 1, "action": r["phase"], "task": r["task"], "reason": r["reason"]}),
            );
        }
    }
    Err(format!("stopped after {} sessions; run again to continue", opts.max_sessions))
}
