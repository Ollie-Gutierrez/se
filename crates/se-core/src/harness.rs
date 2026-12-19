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
    /// `stream-json` (usage and final text parsed from it) or `text`.
    #[serde(default = "text")]
    pub output: String,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub tiers: BTreeMap<String, String>,
}

fn text() -> String {
    "text".into()
}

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
    tiers: BTreeMap<String, String>,
}

/// Tier-to-model mappings from configuration outside the project's work products:
/// `tiers.toml` in `global` first, then the project's untracked `.se/tiers.toml`
/// over it. A tracked project file is refused, since it would put model names
/// into the project.
pub fn load_tiers(root: &Path, global: Option<&Path>) -> Result<BTreeMap<String, String>, String> {
    let mut out = BTreeMap::new();
    let project = root.join(PROJECT_TIERS);
    if crate::git::is_tracked(root, Path::new(PROJECT_TIERS)) {
        return Err(format!(
            "{PROJECT_TIERS} is tracked by git; untrack it or move the mapping to the global tiers.toml so model names stay out of the project"
        ));
    }
    for file in global.map(|g| g.join("tiers.toml")).into_iter().chain([project]) {
        let Ok(src) = std::fs::read_to_string(&file) else { continue };
        let f: TierFile = toml::from_str(&src).map_err(|e| format!("{}: {e}", file.display()))?;
        out.extend(f.tiers);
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
    pub tiers: BTreeMap<String, String>,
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

/// An independent session must run on a model that no author session of its task used.
/// Models come from the tier mapping, so se alone decides them; a clash or a missing
/// mapping is a configuration error and is refused before the session starts.
fn check_independent(root: &Path, action: &Value, model_of: &dyn Fn(&str) -> Option<String>) -> Result<(), String> {
    if action["distinct_from"].is_null() {
        return Ok(());
    }
    let task = action["task"].as_str().unwrap_or_default();
    let tier = action["tier"].as_str().unwrap_or("medium");
    let model = model_of(tier).ok_or_else(|| format!("tier '{tier}' has no model mapping; a reviewer needs one"))?;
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
        let author_tier = a["tier"].as_str().unwrap_or("medium");
        match model_of(author_tier) {
            None => return Err(format!("tier '{author_tier}' has no model mapping; a reviewer needs one")),
            Some(m) if m == model => {
                return Err(format!(
                    "{task}: the reviewer's model is the same as the {} session's; map tiers '{tier}' and '{author_tier}' to different models",
                    a["role"].as_str().unwrap_or("author")
                ));
            }
            Some(_) => {}
        }
    }
    Ok(())
}

pub struct Session {
    pub exit: Option<i32>,
    pub timed_out: bool,
    pub final_text: String,
}

/// Runs one spawn action through the template.
pub fn run_session(
    root: &Path,
    t: &Template,
    action: &Value,
    opts: &Options,
    log: &mut dyn Write,
) -> Result<Session, String> {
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
    let model = opts.tiers.get(tier).or_else(|| t.tiers.get(tier)).cloned();
    if model.is_none() {
        let _ = writeln!(log, "note: tier '{tier}' has no model mapping; the harness default model is used");
    }
    check_independent(root, action, &|tier| opts.tiers.get(tier).or_else(|| t.tiers.get(tier)).cloned())?;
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
        ("se_bin", std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "se".into())),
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
    Ok(Session { exit, timed_out, final_text })
}

/// Final text from a Claude-Code-style stream-json transcript.
pub fn parse_stream_json(raw: &str) -> String {
    let result = raw.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).rfind(|v| v["type"] == "result");
    result.and_then(|r| r["result"].as_str().map(str::to_owned)).unwrap_or_default()
}

/// The step/report loop. Returns the last action (`done`, `blocked` or `wait`).
pub fn run(root: &Path, t: &Template, opts: &Options, log: &mut dyn Write) -> Result<Value, String> {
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
        let model_of = |tier: &str| opts.tiers.get(tier).or_else(|| t.tiers.get(tier)).cloned();
        if action["escalated"] == true {
            let tier = action["tier"].as_str().unwrap_or("strong");
            let reviewer = action["reviewer_tier"].as_str().unwrap_or("strong");
            if model_of(tier).is_some() && model_of(tier) == model_of(reviewer) {
                let task = action["task"].as_str().unwrap_or_default();
                let reason = format!(
                    "escalating to tier '{tier}' would put the implementer on the reviewer's model; map tiers '{tier}' and '{reviewer}' to different models"
                );
                runner::block(root, task, &reason)?;
                let _ = writeln!(log, "blocked: {reason}");
                return Ok(serde_json::json!({"schema": 1, "action": "blocked", "task": task, "reason": reason}));
            }
        }
        let run_id = action["run_id"].as_str().unwrap_or_default().to_owned();
        let _ = writeln!(log, "{run_id}: {} session (tier {})", action["role"].as_str().unwrap_or("?"), action["tier"]);
        let s = run_session(root, t, &action, opts, log)?;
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
