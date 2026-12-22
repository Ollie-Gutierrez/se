use clap::{Args, Parser, Subcommand};
use se_core::check::{self, Finding, Severity};
use se_core::edit::{self, Changes, Edit};
use se_core::graph;
use se_core::item::{File, Id};
use se_core::plan::Plan;
use se_core::project::{self, Project};
use se_core::question::{self, Involvement};
use se_core::reference::{Corpus, Ref};
use se_core::status;
use se_core::{evidence, gate, lint, runner, vcrm};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Prints to stdout, ignoring a closed pipe (e.g. `se ref x | head`).
macro_rules! outln {
    ($($t:tt)*) => {{
        use std::io::Write;
        let _ = writeln!(std::io::stdout(), $($t)*);
    }};
}

/// Exit codes (spec 7.4).
const EXIT_FAILED: u8 = 1;
const EXIT_USAGE: u8 = 2;
/// Gate output lines shown; failures are summarised at the end.
const GATE_TAIL: usize = 40;

#[derive(Parser)]
#[command(name = "se", version, about = "Systems engineering for agent-built software")]
struct Cli {
    /// Machine-readable output
    #[arg(long, global = true)]
    json: bool,
    /// Project root (the directory containing se/); default: search upward
    #[arg(long, global = true, env = "SE_ROOT")]
    root: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Reference corpus excerpt for a topic or process; no topic lists them
    Ref {
        topic: Option<String>,
        /// Corpus directory containing sectionmap.toml
        #[arg(long, env = "SE_CORPUS")]
        corpus: Option<PathBuf>,
    },
    /// Structural checks; exit 1 on errors (and on gaps with --strict)
    Check {
        #[arg(long)]
        strict: bool,
    },
    /// Requirement writing rules; exit 1 on errors
    Lint {
        /// Items to lint; default all
        ids: Vec<String>,
    },
    /// Item counts, TBD/TBR, tasks, check summary
    Status,
    /// Canonical formatting of item files
    Fmt {
        /// List files that would change and exit 1, writing nothing
        #[arg(long)]
        check: bool,
    },
    /// Everything derived from the IDs, records citing them, code and tests naming them
    Impact {
        #[arg(required = true)]
        ids: Vec<String>,
    },
    /// Requirements traceability matrix
    Trace {
        #[arg(long)]
        node: Option<String>,
    },
    /// Add, update or retire items (validated before writing)
    #[command(subcommand)]
    Item(ItemCmd),
    /// Compare baselines
    #[command(subcommand)]
    Baseline(BaselineCmd),
    /// Who answers the questions of a system of interest
    #[command(subcommand)]
    Involvement(InvolvementCmd),
    /// Questions raised in nodes; those routed to the owner wait
    #[command(subcommand)]
    Question(QuestionCmd),
    /// Record needs from answered questions
    #[command(subcommand)]
    Elicit(ElicitCmd),
    /// Play back recorded needs to the owner
    #[command(subcommand)]
    Need(NeedCmd),
    /// Run se/gate MODE and stamp its results with the code fingerprint
    Gate {
        #[arg(default_value = "full")]
        mode: String,
    },
    /// Evidence records from all adapters; --check runs adapter fixtures
    Evidence {
        #[arg(long)]
        check: bool,
    },
    /// Record a human Demonstration, Inspection or validation result
    Sign {
        id: String,
        #[arg(long, value_parser = ["pass", "fail"])]
        result: String,
        #[arg(long, default_value = "D")]
        method: String,
        #[arg(long)]
        notes: Option<String>,
        /// Signer; default: git user.name
        #[arg(long)]
        by: Option<String>,
    },
    /// Verification matrix from fresh evidence; --strict fails unless all satisfied
    Vcrm {
        #[arg(long)]
        strict: bool,
    },
    /// Next runnable task (exit 4: no open tasks, 5: only blocked or waiting work)
    Next {
        /// Skip tasks that already have a session running
        #[arg(long)]
        fresh: bool,
    },
    /// Next action for the executor (spec 9.4)
    Step {
        #[arg(long)]
        task: Option<String>,
        /// Start new work rather than resume a running task
        #[arg(long)]
        fresh: bool,
    },
    /// Report a finished session; the core verifies it and advances the task
    Report {
        run_id: String,
        /// The session's final message (the assessor's report)
        #[arg(long)]
        output_file: Option<PathBuf>,
    },
    /// Whether the running session may write PATH (exit 1 with the reason if not)
    Allowed {
        #[arg(long)]
        run: String,
        path: String,
    },
    /// Headless executor: run the step/report loop through an agent CLI
    Run {
        #[arg(long)]
        task: Option<String>,
        /// Built-in launch template name
        #[arg(long, default_value = "maki")]
        harness: String,
        /// Launch template file instead of a built-in
        #[arg(long)]
        harness_file: Option<PathBuf>,
        /// Map a tier to a model for this run, e.g. strong=provider/model; comma-separate models to list several; overrides the config files
        #[arg(long = "tier", value_name = "TIER=MODEL")]
        tiers: Vec<String>,
        #[arg(long, default_value_t = 20)]
        max_sessions: u32,
        /// Seconds before a session is killed
        #[arg(long, default_value_t = 1800)]
        timeout: u64,
    },
    /// Review records at Project Plan gates
    #[command(subcommand)]
    Review(ReviewCmd),
    /// Set to todo each task that delivers a baselined item changed since the baseline
    Reopen,
    /// The compiled brief a role would get for a task
    Brief {
        task: String,
        #[arg(long, default_value = "implementer")]
        role: String,
    },
    /// Move a task back to a phase (owner command; refused inside a session)
    #[command(hide = true)] // owner-only: not part of the executor-facing command surface (IF-001)
    Rewind {
        task: String,
        /// The phase the task goes back to
        #[arg(long, value_parser = ["writer", "implementer", "review"])]
        to: String,
        /// Move a changed locked test's hash forward under an approved CHG
        #[arg(long)]
        relock: bool,
    },
}

#[derive(Args)]
struct ChangeArgs {
    #[arg(long)]
    title: Option<String>,
    /// key=value; an empty value removes the attribute
    #[arg(long = "set", value_name = "KEY=VALUE")]
    set: Vec<String>,
    #[arg(long = "unset", value_name = "KEY")]
    unset: Vec<String>,
    #[arg(long)]
    body: Option<String>,
}

#[derive(Subcommand)]
enum ItemCmd {
    /// Add an item with the next free ID for PREFIX
    Add {
        prefix: String,
        #[arg(long, default_value = "root")]
        node: String,
        #[command(flatten)]
        changes: ChangeArgs,
    },
    #[command(alias = "set")]
    Update {
        id: String,
        #[command(flatten)]
        changes: ChangeArgs,
    },
    /// Retire an item; it stays in its file so the ID is never reused
    Retire {
        id: String,
        #[arg(long)]
        reason: String,
    },
    /// List items; --key lists the requirements the owner designates as key
    List {
        #[arg(long)]
        key: bool,
    },
    /// Show an item with its key designation
    Show { id: String },
}

#[derive(Subcommand)]
enum InvolvementCmd {
    /// Route the questions of NODE to the owner or to agents
    Set {
        node: String,
        #[arg(value_parser = ["owner", "agents"])]
        who: String,
    },
}

#[derive(Subcommand)]
enum QuestionCmd {
    Add {
        #[arg(long)]
        node: String,
        text: String,
    },
    List {
        /// Only questions waiting on the owner
        #[arg(long)]
        waiting: bool,
    },
    Answer {
        id: String,
        text: String,
    },
}

#[derive(Subcommand)]
enum ElicitCmd {
    /// Record a need citing an answered question
    Need {
        #[arg(long)]
        question: String,
        #[arg(long)]
        text: String,
    },
}

#[derive(Subcommand)]
enum NeedCmd {
    /// Mark a need played back to the owner
    Playback { id: String },
}

#[derive(Subcommand)]
enum BaselineCmd {
    /// Requirements added, changed, removed and interface maturity changes between two baselines
    Report { from: String, to: String },
}

#[derive(Subcommand)]
enum ReviewCmd {
    /// Fail unless the gate has a review record (and owner sign-off where planned)
    Check { gate: String },
}

type Res = Result<u8, Box<dyn std::error::Error>>;

fn usage(msg: impl Into<String>) -> Box<dyn std::error::Error> {
    msg.into().into()
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let j = cli.json;
    let result = match cli.command {
        Command::Ref { topic, corpus } => match corpus {
            Some(c) => cmd_ref(topic.as_deref(), &c, j),
            None => Err(usage("no reference corpus: set SE_CORPUS or pass --corpus DIR")),
        },
        cmd => locate(cli.root).and_then(|root| run(cmd, &root, j)),
    };
    match result {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            if j {
                outln!("{}", json!({"schema": 1, "error": e.to_string()}));
            } else {
                eprintln!("se: {e}");
            }
            ExitCode::from(EXIT_USAGE)
        }
    }
}

fn locate(root: Option<PathBuf>) -> Result<PathBuf, Box<dyn std::error::Error>> {
    match root {
        Some(r) if r.join(project::SE_DIR).is_dir() => Ok(r),
        Some(r) => Err(usage(format!("{} has no se/ directory", r.display()))),
        None => project::find_root(&std::env::current_dir()?)
            .ok_or_else(|| usage("no se/ directory here or above; run from a project or pass --root")),
    }
}

fn run(cmd: Command, root: &Path, j: bool) -> Res {
    if let Command::Review(ReviewCmd::Check { gate }) = &cmd {
        return Ok(match se_core::review::check(root, gate) {
            Ok(()) => {
                outln!("{}", if j { json!({"schema": 1, "ok": true}).to_string() } else { format!("{gate}: ok") });
                0
            }
            Err(msg) => {
                outln!("{}", if j { json!({"schema": 1, "ok": false, "reason": msg}).to_string() } else { msg });
                EXIT_FAILED
            }
        });
    }
    let p = Project::load(root)?;
    match cmd {
        Command::Ref { .. } | Command::Review(_) => unreachable!("handled before loading a project"),
        Command::Check { strict } => cmd_check(&p, strict, j),
        Command::Status => cmd_status(&p, j),
        Command::Next { fresh } => cmd_next(&p, fresh, j),
        Command::Step { task, fresh } => {
            let id = task.map(|t| parse_ids(&p, &[t]).map(|mut v| v.remove(0))).transpose()?;
            let a = runner::step(&p.root, id.as_ref(), fresh).map_err(usage)?;
            outln!("{}", if j { a.to_string() } else { serde_json::to_string_pretty(&a)? });
            Ok(0)
        }
        Command::Report { run_id, output_file } => {
            let out = output_file.map(std::fs::read_to_string).transpose()?;
            let r = runner::report(&p.root, &run_id, out.as_deref()).map_err(usage)?;
            outln!("{}", if j { r.to_string() } else { serde_json::to_string_pretty(&r)? });
            Ok(if r["ok"] == true { 0 } else { EXIT_FAILED })
        }
        Command::Allowed { run, path } => match runner::allowed_write(&p.root, &run, &path) {
            Ok(()) => {
                if j {
                    outln!("{}", json!({"schema": 1, "ok": true}));
                }
                Ok(0)
            }
            Err(reason) => {
                if j {
                    outln!("{}", json!({"schema": 1, "ok": false, "reason": reason}));
                } else {
                    outln!("{reason}");
                }
                Ok(EXIT_FAILED)
            }
        },
        Command::Run { task, harness, harness_file, tiers, max_sessions, timeout } => {
            se_core::gate::require_sandbox().map_err(usage)?;
            let template = se_core::harness::Template::load(&harness, harness_file.as_deref()).map_err(usage)?;
            let task = task.map(|t| parse_ids(&p, &[t]).map(|mut v| v.remove(0))).transpose()?;
            let mut mapped = se_core::harness::load_tiers(&p.root, se_core::harness::global_config_dir().as_deref())
                .map_err(usage)?;
            for t in &tiers {
                let (a, b) = t.split_once('=').ok_or_else(|| usage(format!("--tier '{t}' must be TIER=MODEL")))?;
                mapped.insert(a.to_owned(), b.split(',').map(str::to_owned).collect());
            }
            let tiers = mapped;
            let opts = se_core::harness::Options {
                task,
                max_sessions,
                timeout: std::time::Duration::from_secs(timeout),
                tiers,
            };
            let mut log = std::io::stderr();
            let last = se_core::harness::run(&p.root, &template, &opts, &mut log).map_err(usage)?;
            outln!(
                "{}",
                if j {
                    last.to_string()
                } else {
                    format!("{} {}", last["action"].as_str().unwrap_or("?"), last["reason"].as_str().unwrap_or(""))
                }
            );
            Ok(match last["action"].as_str() {
                Some("done") => 0,
                Some("wait") => 5,
                _ => EXIT_FAILED,
            })
        }
        Command::Brief { task, role } => {
            let id = parse_ids(&p, &[task])?.remove(0);
            let role = runner::Role::parse(&role)
                .ok_or_else(|| usage("role must be test-engineer, implementer or assessor"))?;
            let b = runner::brief(&p.root, &id, role).map_err(usage)?;
            if j {
                outln!("{}", json!({"schema": 1, "brief": b}));
            } else {
                outln!("{b}");
            }
            Ok(0)
        }
        Command::Rewind { task, to, relock } => {
            let id = parse_ids(&p, &[task])?.remove(0);
            let r = runner::rewind(&p.root, &id, &to, relock).map_err(usage)?;
            outln!("{}", if j { r.to_string() } else { serde_json::to_string_pretty(&r)? });
            Ok(0)
        }
        Command::Lint { ids } => cmd_lint(&p, &ids, j),
        Command::Fmt { check } => cmd_fmt(&p, check, j),
        Command::Impact { ids } => cmd_impact(&p, &ids, j),
        Command::Trace { node } => cmd_trace(&p, node.as_deref(), j),
        Command::Item(c) => cmd_item(&p, c, j),
        Command::Baseline(BaselineCmd::Report { from, to }) => cmd_baseline(&p, &from, &to, j),
        Command::Involvement(InvolvementCmd::Set { node, who }) => {
            let how = if who == "agents" { Involvement::Agents } else { Involvement::Owner };
            question::set_involvement(&p.root, &node, how)?;
            if j {
                outln!("{}", json!({"schema": 1, "node": node, "involvement": who}));
            } else {
                outln!("{node}: {who}");
            }
            Ok(0)
        }
        Command::Question(c) => cmd_question(&p, c, j),
        Command::Elicit(ElicitCmd::Need { question: q, text }) => {
            let want = Id::parse(&q).ok_or_else(|| usage(format!("'{q}' is not a question ID")))?;
            let found = question::questions(&p.root).into_iter().find(|x| Id::parse(&x.id).as_ref() == Some(&want));
            let found = found.ok_or_else(|| usage(format!("{q} does not exist")))?;
            if found.answer.is_none() {
                return Err(usage(format!("{} has no answer; ask the owner first", found.id)));
            }
            let stk = p
                .items()
                .find(|i| i.id.prefix == "STK")
                .ok_or_else(|| usage("no stakeholder (STK) to name as the source"))?;
            let set = [
                ("source", stk.id.raw.as_str()),
                ("rationale", "Stated by the owner in answer to a question."),
                ("priority", "TBD"),
                ("validate", "TBD"),
                ("group", "function"),
                ("question", found.id.as_str()),
            ]
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .collect();
            let mut set: Vec<(String, String)> = set;
            set.push(("statement".into(), text));
            let title = format!("Need from {}", found.id);
            let body = format!("The stakeholders need the system to meet the owner's answer to {}.", found.id);
            let c = Changes { title: Some(title), set, unset: vec![], body: Some(body) };
            let a = edit::apply(&p, Edit::Add { prefix: "NEED".into(), node: "root".into(), changes: c });
            match a {
                Ok(a) => {
                    if j {
                        outln!(
                            "{}",
                            json!({"schema": 1, "ok": true, "id": a.id.raw, "file": a.file, "question": found.id})
                        );
                    } else {
                        outln!("{} written to {} from {}", a.id, a.file.display(), found.id);
                    }
                    Ok(0)
                }
                Err(edit::Error::Rejected(fs)) => {
                    if j {
                        outln!("{}", json!({"schema": 1, "ok": false, "findings": fs}));
                    } else {
                        outln!("rejected, nothing written:");
                        print_findings(&fs);
                    }
                    Ok(EXIT_FAILED)
                }
                Err(e) => Err(e.into()),
            }
        }
        Command::Need(NeedCmd::Playback { id }) => {
            let nid = Id::parse(&id).ok_or_else(|| usage(format!("'{id}' is not an item ID")))?;
            let need =
                p.get(&nid).filter(|i| i.id.prefix == "NEED").ok_or_else(|| usage(format!("{id} is not a need")))?;
            let statement = need.get("statement").unwrap_or(&need.body).to_owned();
            if j {
                outln!("{}", json!({"schema": 1, "ok": true, "id": need.id.raw, "statement": statement}));
            } else {
                outln!("Playback {}: {}", need.id, statement);
            }
            let c = Changes { set: vec![("played-back".into(), "yes".into())], ..Changes::default() };
            edit::apply(&p, Edit::Update { id: nid, changes: c })?;
            Ok(0)
        }
        Command::Reopen => {
            let ids = se_core::change::reopen(&p).map_err(usage)?;
            if j {
                outln!("{}", json!({"schema": 1, "reopened": ids.iter().map(|i| i.raw.clone()).collect::<Vec<_>>()}));
            } else {
                for i in &ids {
                    outln!("reopened {i}");
                }
            }
            Ok(0)
        }
        Command::Gate { mode } => cmd_gate(&p, &mode, j),
        Command::Evidence { check } => cmd_evidence(&p, check, j),
        Command::Sign { id, result, method, notes, by } => cmd_sign(&p, &id, &result, &method, notes, by, j),
        Command::Vcrm { strict } => cmd_vcrm(&p, strict, j),
    }
}

fn cmd_question(p: &Project, c: QuestionCmd, j: bool) -> Res {
    match c {
        QuestionCmd::Add { node, text } => {
            let id = question::add_question(&p.root, &node, &text).map_err(usage)?;
            if j {
                outln!("{}", json!({"schema": 1, "id": id}));
            } else {
                outln!("{id}");
            }
        }
        QuestionCmd::Answer { id, text } => {
            question::answer_question(&p.root, &id, &text).map_err(usage)?;
            if j {
                outln!("{}", json!({"schema": 1, "id": id, "answered": true}));
            } else {
                outln!("{id} answered");
            }
        }
        QuestionCmd::List { waiting } => {
            let qs: Vec<_> =
                question::questions(&p.root).into_iter().filter(|q| !waiting || q.waiting(&p.root)).collect();
            if j {
                let v: Vec<_> = qs
                    .iter()
                    .map(|q| {
                        json!({"id": q.id, "node": q.node, "text": q.text, "answer": q.answer, "waiting": q.waiting(&p.root)})
                    })
                    .collect();
                outln!("{}", json!({"schema": 1, "questions": v}));
            } else {
                for q in &qs {
                    outln!(
                        "{} [{}] {}{}",
                        q.id,
                        q.node,
                        q.text,
                        q.answer.as_ref().map_or(String::new(), |a| format!(" -> {a}"))
                    );
                }
            }
        }
    }
    Ok(0)
}

fn cmd_gate(p: &Project, mode: &str, j: bool) -> Res {
    let run = gate::run(&p.root, mode).map_err(usage)?;
    let fs = check::check(p, false);
    let errors = fs.iter().filter(|f| f.severity == Severity::Error).count();
    let ok = run.code == 0 && errors == 0 && run.unstamped.is_none();
    let lines: Vec<&str> = run.output.lines().collect();
    let tail = &lines[lines.len().saturating_sub(GATE_TAIL)..];
    if j {
        outln!(
            "{}",
            json!({"schema": 1, "ok": ok, "mode": mode, "exit": run.code, "fingerprint": run.fingerprint,
                "unstamped": run.unstamped, "check_errors": errors, "findings": fs, "tail": tail.join("\n")})
        );
    } else {
        for l in tail {
            outln!("{l}");
        }
        outln!("gate {mode}: exit {}", run.code);
        if let Some(u) = &run.unstamped {
            outln!("not stamped: {u}");
        }
        print_findings(&fs);
        outln!("check: {errors} error(s)");
    }
    Ok(if ok { 0 } else { EXIT_FAILED })
}

fn cmd_evidence(p: &Project, fixtures: bool, j: bool) -> Res {
    let semp = Plan::load(&p.root)?;
    if fixtures {
        let problems = evidence::check_fixtures(&p.root, &semp);
        if j {
            outln!("{}", json!({"schema": 1, "ok": problems.is_empty(), "problems": problems}));
        } else {
            for pr in &problems {
                outln!("{pr}");
            }
            outln!("{} adapter problem(s)", problems.len());
        }
        return Ok(if problems.is_empty() { 0 } else { EXIT_FAILED });
    }
    let c = evidence::collect(&p.root, &semp);
    if j {
        outln!("{}", json!({"schema": 1, "ok": c.problems.is_empty(), "records": c.records, "problems": c.problems}));
    } else {
        for r in &c.records {
            let what = match r.kind {
                evidence::Kind::Verdict => format!("{:?}", r.result.unwrap_or(evidence::Verdict::Fail)).to_lowercase(),
                evidence::Kind::Measurement => {
                    format!(
                        "{} x{} {}",
                        r.metric.as_deref().unwrap_or("?"),
                        r.all_samples().len(),
                        r.unit.as_deref().unwrap_or("")
                    )
                }
            };
            let fp = r.fingerprint.as_deref().map_or("unstamped".to_owned(), |f| f.chars().take(10).collect());
            outln!("{} {} {what} [{fp}] {}", r.item, r.method, r.source.as_deref().unwrap_or(""));
        }
        for pr in &c.problems {
            outln!("problem: {pr}");
        }
        outln!("{} record(s), {} problem(s)", c.records.len(), c.problems.len());
    }
    Ok(if c.problems.is_empty() { 0 } else { EXIT_FAILED })
}

fn cmd_sign(
    p: &Project,
    raw: &str,
    result: &str,
    method: &str,
    notes: Option<String>,
    by: Option<String>,
    j: bool,
) -> Res {
    let id = parse_ids(p, &[raw.to_owned()])?.remove(0);
    let by = by
        .or_else(|| se_core::git::user_name(&p.root))
        .ok_or_else(|| usage("no signer: pass --by or set git user.name"))?;
    let verdict = if result == "pass" { evidence::Verdict::Pass } else { evidence::Verdict::Fail };
    let mut r = evidence::Record::verdict(&id.raw, method, verdict);
    r.validate().map_err(usage)?;
    r.signed = Some(by);
    r.notes = notes;
    // A record for an item naming `inspects:` files is stamped with the
    // fingerprint of those files, `se/` included; any other record with all
    // code's.
    let inspects: Vec<&str> = p.get(&id).map(|i| i.list("inspects")).filter(|ps| !ps.is_empty()).unwrap_or_default();
    r.fingerprint = if inspects.is_empty() {
        se_core::git::fingerprint(&p.root).ok()
    } else {
        se_core::git::scoped_fingerprint(&p.root, &inspects).ok()
    };
    r.ts = Some(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs());
    let path = p.root.join(evidence::SIGNED_FILE);
    std::fs::create_dir_all(path.parent().expect("signed file has a parent"))?;
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&path)?;
    use std::io::Write;
    writeln!(f, "{}", serde_json::to_string(&r)?)?;
    if j {
        outln!("{}", json!({"schema": 1, "ok": true, "record": r}));
    } else {
        outln!("signed {id} {method} {result}");
    }
    Ok(0)
}

fn cmd_vcrm(p: &Project, strict: bool, j: bool) -> Res {
    let semp = Plan::load(&p.root)?;
    let c = evidence::collect(&p.root, &semp);
    let envs: Vec<String> =
        semp.table("Environments").unwrap_or_default().into_iter().filter_map(|r| r.into_iter().next()).collect();
    let fp = se_core::git::fingerprint(&p.root).ok();
    let m = vcrm::build(p, &c.records, fp.as_deref(), &envs);
    let ok = c.problems.is_empty() && (!strict || m.rows.iter().all(|r| r.status == vcrm::Status::Satisfied));
    if j {
        let mut v = serde_json::to_value(&m)?;
        v["schema"] = json!(1);
        v["ok"] = json!(ok);
        v["problems"] = json!(c.problems);
        outln!("{v}");
        return Ok(if ok { 0 } else { EXIT_FAILED });
    }
    for r in &m.rows {
        let methods: Vec<String> = r.methods.iter().map(|x| format!("{} {}", x.method, x.status.label())).collect();
        outln!("{} {:<11} {} [{}]", r.id, r.status.label(), r.title, methods.join(", "));
        for d in r.methods.iter().flat_map(|x| &x.detail) {
            outln!("    {d}");
        }
    }
    for o in &m.orphans {
        outln!("evidence for unknown item: {o}");
    }
    for pr in &c.problems {
        outln!("problem: {pr}");
    }
    let sat = m.rows.iter().filter(|r| r.status == vcrm::Status::Satisfied).count();
    outln!("{sat}/{} satisfied", m.rows.len());
    Ok(if ok { 0 } else { EXIT_FAILED })
}

fn print_findings(fs: &[Finding]) {
    for f in fs {
        let sev = match f.severity {
            Severity::Error => "error",
            Severity::Gap => "gap",
            Severity::Warning => "warning",
        };
        outln!("{}:{}: {sev}[{}] {}", f.file.display(), f.line, f.code, f.message);
    }
}

fn cmd_check(p: &Project, strict: bool, j: bool) -> Res {
    let mut fs = check::check(p, strict);
    fs.extend(se_core::baseline::check(p));
    let count = |s| fs.iter().filter(|f| f.severity == s).count();
    let (e, g, w) = (count(Severity::Error), count(Severity::Gap), count(Severity::Warning));
    let ok = e == 0 && (!strict || g == 0);
    if j {
        outln!("{}", json!({"schema": 1, "ok": ok, "errors": e, "gaps": g, "warnings": w, "findings": fs}));
    } else {
        print_findings(&fs);
        outln!("{e} error(s), {g} gap(s), {w} warning(s)");
    }
    Ok(if ok { 0 } else { EXIT_FAILED })
}

fn cmd_lint(p: &Project, raw: &[String], j: bool) -> Res {
    let ids = parse_ids(p, raw)?;
    let terms = lint::SolutionTerms::from_plan(&Plan::load(&p.root)?);
    let fs = lint::lint(p.items().filter(|i| ids.is_empty() || ids.contains(&i.id)), &terms);
    let errors = fs.iter().filter(|f| f.severity == Severity::Error).count();
    let warnings = fs.len() - errors;
    if j {
        outln!("{}", json!({"schema": 1, "ok": errors == 0, "errors": errors, "warnings": warnings, "findings": fs}));
    } else {
        print_findings(&fs);
        outln!("{errors} error(s), {warnings} warning(s)");
    }
    Ok(if errors == 0 { 0 } else { EXIT_FAILED })
}

fn cmd_next(p: &Project, fresh: bool, j: bool) -> Res {
    let (code, v) = match runner::next(&p.root, p, fresh) {
        runner::Next::Task(t) => (0, json!({"schema": 1, "task": t.raw})),
        runner::Next::Empty => (4, json!({"schema": 1, "task": null, "reason": "no open tasks"})),
        runner::Next::OnlyBlocked(w) => (5, json!({"schema": 1, "task": null, "waiting": w})),
    };
    if j {
        outln!("{v}");
    } else if let Some(t) = v["task"].as_str() {
        outln!("{t}");
    } else {
        outln!("{}", v["reason"].as_str().map(str::to_owned).unwrap_or_else(|| v["waiting"].to_string()));
    }
    Ok(code)
}

fn cmd_status(p: &Project, j: bool) -> Res {
    let s = status::status(p)?;
    if j {
        let mut v = serde_json::to_value(&s)?;
        v["schema"] = json!(1);
        outln!("{v}");
        return Ok(0);
    }
    if s.nodes.is_empty() {
        outln!("no items yet");
    }
    for (node, counts) in &s.nodes {
        let c: Vec<String> = counts.iter().map(|(k, v)| format!("{k} {v}")).collect();
        outln!("{node}: {}", c.join(", "));
    }
    outln!("retired {}, TBD {}, TBR {}", s.retired, s.tbd, s.tbr);
    if !s.tasks.is_empty() {
        let t: Vec<String> = s.tasks.iter().map(|(k, v)| format!("{k} {v}")).collect();
        outln!("tasks: {}", t.join(", "));
    }
    outln!("check: {} error(s), {} gap(s), {} warning(s)", s.errors, s.gaps, s.warnings);
    Ok(0)
}

fn cmd_fmt(p: &Project, check_only: bool, j: bool) -> Res {
    let mut changed = Vec::new();
    let mut skipped = Vec::new();
    for f in &p.files {
        if p.parse_issues.iter().any(|(path, _)| path == &f.path) {
            skipped.push(f.path.display().to_string());
            continue;
        }
        let full = p.root.join(&f.path);
        let on_disk = std::fs::read_to_string(&full)?;
        let canonical = f.render();
        // Formatting must never change meaning.
        let shape = |x: &File| x.items().map(|i| (i.id.raw.clone(), i.attrs.len())).collect::<Vec<_>>();
        if shape(&File::parse(f.path.clone(), &canonical).0) != shape(f) {
            return Err(usage(format!(
                "{}: formatting would change item structure; this is a bug in se",
                f.path.display()
            )));
        }
        if canonical != on_disk {
            changed.push(f.path.display().to_string());
            if !check_only {
                std::fs::write(&full, canonical)?;
            }
        }
    }
    if j {
        outln!("{}", json!({"schema": 1, "changed": changed, "skipped_parse_errors": skipped, "check": check_only}));
    } else {
        for c in &changed {
            outln!("{}{c}", if check_only { "would format " } else { "formatted " });
        }
        for s in &skipped {
            outln!("skipped {s}: fix the parse errors `se check` reports first");
        }
    }
    Ok(if (check_only && !changed.is_empty()) || !skipped.is_empty() { EXIT_FAILED } else { 0 })
}

fn parse_ids(p: &Project, raw: &[String]) -> Result<Vec<Id>, Box<dyn std::error::Error>> {
    raw.iter()
        .map(|r| {
            let id = Id::parse(r).ok_or_else(|| usage(format!("'{r}' is not an item ID")))?;
            p.get(&id).map(|i| i.id.clone()).ok_or_else(|| usage(format!("{r} does not exist")))
        })
        .collect()
}

fn cmd_impact(p: &Project, raw: &[String], j: bool) -> Res {
    let ids = parse_ids(p, raw)?;
    let im = graph::impact(p, &ids);
    if j {
        let mut v = serde_json::to_value(&im)?;
        v["schema"] = json!(1);
        outln!("{v}");
        return Ok(0);
    }
    let list = |v: &[String]| {
        if v.is_empty() { "none".to_owned() } else { v.join(", ") }
    };
    outln!("derived: {}", list(&im.derived));
    outln!("records: {}", list(&im.records));
    if im.code.is_empty() {
        outln!("code: none");
    } else {
        outln!("code:");
        for c in &im.code {
            outln!("  {}:{} [{}] {}", c.file.display(), c.line, c.id, c.text);
        }
    }
    Ok(0)
}

fn cmd_trace(p: &Project, node: Option<&str>, j: bool) -> Res {
    let rows = graph::trace(p, node);
    if j {
        outln!("{}", json!({"schema": 1, "rows": rows}));
        return Ok(0);
    }
    let dash = |v: &[String]| {
        if v.is_empty() { "-".to_owned() } else { v.join(", ") }
    };
    for r in &rows {
        let retired = if r.retired { " (retired)" } else { "" };
        outln!("{} {}{retired}\n  from: {}\n  to:   {}", r.id, r.title, dash(&r.parents), dash(&r.children));
    }
    Ok(0)
}

fn changes(a: ChangeArgs) -> Result<Changes, Box<dyn std::error::Error>> {
    let set = a
        .set
        .into_iter()
        .map(|kv| {
            kv.split_once('=')
                .map(|(k, v)| (k.trim().to_owned(), v.to_owned()))
                .ok_or_else(|| usage(format!("--set '{kv}' must be KEY=VALUE")))
        })
        .collect::<Result<_, _>>()?;
    Ok(Changes { title: a.title, set, unset: a.unset, body: a.body })
}

fn cmd_baseline(p: &Project, from: &str, to: &str, j: bool) -> Res {
    let r = se_core::baseline::report(&p.root, from, to).map_err(usage)?;
    if j {
        let mut v = serde_json::to_value(&r)?;
        v["schema"] = json!(1);
        outln!("{v}");
        return Ok(0);
    }
    outln!("added: {}\nchanged: {}\nremoved: {}", r.added, r.changed, r.removed);
    for m in &r.maturity {
        outln!("{} maturity: {} -> {}", m.id, m.from.as_deref().unwrap_or("none"), m.to.as_deref().unwrap_or("none"));
    }
    Ok(0)
}

fn is_key(i: &se_core::item::Item) -> bool {
    i.get("key").is_some_and(|k| k.trim() == "yes")
}

fn cmd_item(p: &Project, c: ItemCmd, j: bool) -> Res {
    let id_arg = |s: &str| Id::parse(s).ok_or_else(|| usage(format!("'{s}' is not an item ID")));
    let e = match c {
        ItemCmd::List { key } => {
            let items: Vec<_> = p.items().filter(|i| !key || is_key(i)).collect();
            if j {
                let v: Vec<_> =
                    items.iter().map(|i| json!({"id": i.id.raw, "title": i.title, "key": is_key(i)})).collect();
                outln!("{}", json!({"schema": 1, "items": v}));
            } else {
                for i in items {
                    outln!("{} {}", i.id, i.title);
                }
            }
            return Ok(0);
        }
        ItemCmd::Show { id } => {
            let item = p.get(&id_arg(&id)?).ok_or_else(|| usage(format!("{id} does not exist")))?;
            if j {
                outln!("{}", json!({"schema": 1, "id": item.id.raw, "title": item.title, "key": is_key(item)}));
            } else {
                outln!("{} {}", item.id, item.title);
                outln!("key: {}", if is_key(item) { "yes" } else { "no" });
                for a in item.attrs.iter().filter(|a| a.key != "key") {
                    outln!("{}: {}", a.key, a.value);
                }
            }
            return Ok(0);
        }
        ItemCmd::Add { prefix, node, changes: a } => Edit::Add { prefix, node, changes: changes(a)? },
        ItemCmd::Update { id, changes: a } => Edit::Update { id: id_arg(&id)?, changes: changes(a)? },
        ItemCmd::Retire { id, reason } => Edit::Retire { id: id_arg(&id)?, reason },
    };
    match edit::apply(p, e) {
        Ok(a) => {
            if j {
                outln!("{}", json!({"schema": 1, "ok": true, "id": a.id.raw, "file": a.file, "findings": a.findings}));
            } else {
                outln!("{} written to {}", a.id, a.file.display());
                print_findings(&a.findings);
            }
            Ok(0)
        }
        Err(edit::Error::Rejected(fs)) => {
            if j {
                outln!("{}", json!({"schema": 1, "ok": false, "findings": fs}));
            } else {
                outln!("rejected, nothing written:");
                print_findings(&fs);
            }
            Ok(EXIT_FAILED)
        }
        Err(e) => Err(e.into()),
    }
}

fn cmd_ref(topic: Option<&str>, dir: &Path, j: bool) -> Res {
    let corpus = Corpus::load(dir)?;
    let Some(topic) = topic else {
        if j {
            let topics: Vec<_> = corpus
                .topics()
                .iter()
                .map(|t| json!({"key": t.key, "from": t.from, "to": t.to, "content": t.content}))
                .collect();
            let processes: Vec<_> = corpus.process_keys().collect();
            outln!("{}", json!({"schema": 1, "topics": topics, "processes": processes}));
        } else {
            for t in corpus.topics() {
                let to = t.to.map_or("end".to_owned(), |n| n.to_string());
                outln!("{:<26} p.{}-{:<4} {}", t.key, t.from, to, t.content);
            }
            outln!("\nprocesses: {}", corpus.process_keys().collect::<Vec<_>>().join(", "));
        }
        return Ok(0);
    };
    match corpus.lookup(topic)? {
        Ref::Topic { topic: t, from, to, text } => {
            if j {
                let v = json!({"schema": 1, "kind": "topic", "key": t.key, "from": from, "to": to,
                    "content": t.content, "process": t.process, "text": text});
                outln!("{v}");
            } else {
                let procs = if t.process.is_empty() { String::new() } else { format!(" [{}]", t.process.join(", ")) };
                outln!("{}: p.{from} to p.{to}: {}{procs}\n\n{text}", t.key, t.content);
            }
        }
        Ref::Process { key, text } => {
            if j {
                outln!("{}", json!({"schema": 1, "kind": "process", "key": key, "text": text}));
            } else {
                outln!("{key}: process map\n\n{text}");
            }
        }
    }
    Ok(0)
}
