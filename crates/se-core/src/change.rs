//! Change control on baselined items: items that differ from the latest
//! baseline tag (`se/*`) need a new or changed CHG or DEF citing them. That
//! covers every baselined work product — requirements, design rules,
//! elements and decisions, whose kinds are not records. Once the changed text
//! is in git history — a commit made outside se (STR-040), or the commit a
//! finished session leaves — that record must also be
//! approved, so an outside contribution passes the same review as agent work.
//! A commit that changed product or test paths and is no task commit — only
//! the exact subject `se run` writes, `feat(TSK-n): ...` or `test(TSK-n): ...`
//! for a task in `se/tasks.md`, is one; a subject that merely mentions `TSK-`
//! is not — is an external change, and it is clear only while the review ledger
//! holds a verdict for it under the key `EXT:<commit>` that is not fail. The
//! commits since the baseline are found by walking history, the commits
//! reachable from HEAD and not from the baseline tag, not by reading the
//! reflog, so a fresh clone, whose reflog records no commits, and a
//! fast-forward pull, whose reflog lines start `pull:`, report the
//! contributor's commit too. A walk that fails — HEAD on an unborn branch,
//! so `git log <base>..HEAD` errors — cannot show there are no external
//! commits, so it is a finding naming the baseline and git's error, never a
//! silent pass.

use crate::check::{Finding, Severity};
use crate::gate;
use crate::git;
use crate::item::{File, Id, Item, first_word, render_item};
use crate::project::{Project, SE_DIR};
use crate::review;
use crate::runner::{self, LEDGER_FILE, Phase};
use crate::schema::{self, Domain};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Rendered text of each item in the version of `file` at `rev`.
fn items_at(root: &Path, rev: &str, file: &Path) -> Option<HashMap<Id, String>> {
    let src = git::show(root, rev, file)?;
    let (f, _) = File::parse(file.to_path_buf(), &src);
    Some(f.items().map(|i| (i.id.clone(), render_item(i))).collect())
}

/// Whether `i` is a change record that can cover a change, rather than a
/// baselined work product whose own changes need a record. Decisions sit in
/// the record domain, but they are design work products like a DR or an EL:
/// a changed DEC needs a CHG or DEF citing it (STR-019).
fn is_record(i: &Item) -> bool {
    i.id.prefix != "DEC" && schema::kind(&i.id.prefix).is_none_or(|k| k.domain == Domain::Record)
}

/// Whether the owner approved the record: the first word of `approved:` is
/// exactly `yes`, in any case, so `approved: yesterday` is no approval.
fn approved(i: &Item) -> bool {
    i.get("approved").is_some_and(|a| first_word(a).eq_ignore_ascii_case("yes"))
}

/// Whether record `r` cites item `id`, by `from:` or by naming it in the body.
fn cites(r: &Item, id: &Id) -> bool {
    matches!(r.id.prefix.as_str(), "CHG" | "DEF") && (r.ids("from").contains(id) || Id::find_all(&r.body).contains(id))
}

/// How the change records stand for one changed baselined item.
enum Cover {
    /// No new or changed record cites the item.
    Uncited,
    /// A record cites it, but none the owner approved.
    Unapproved,
    /// A record the owner approved cites it.
    Approved,
}

/// Baselined items whose content differs from the baseline, with how their
/// change records stand and whether the changed text is already in git
/// history (`true`) or only in the working tree (`false`).
fn changed(p: &Project) -> Vec<(&Item, Cover, bool)> {
    let Some(tag) = git::latest_baseline(&p.root) else { return Vec::new() };
    let mut base: HashMap<&Path, Option<HashMap<Id, String>>> = HashMap::new();
    for f in &p.files {
        base.insert(&f.path, items_at(&p.root, &tag, &f.path));
    }
    let was = |i: &Item| base.get(i.file.as_path()).and_then(|m| m.as_ref()).and_then(|m| m.get(&i.id));
    let records: Vec<&Item> =
        p.items().filter(|i| is_record(i) && was(i).is_none_or(|t| *t != render_item(i))).collect();
    // Committed text of each file holding a changed item, read once per file.
    let mut head: HashMap<&Path, Option<HashMap<Id, String>>> = HashMap::new();
    let mut out = Vec::new();
    for i in p.items().filter(|i| !is_record(i)).filter(|i| was(i).is_some_and(|t| *t != render_item(i))) {
        let cover = if records.iter().any(|r| cites(r, &i.id) && approved(r)) {
            Cover::Approved
        } else if records.iter().any(|r| cites(r, &i.id)) {
            Cover::Unapproved
        } else {
            Cover::Uncited
        };
        let committed = head.entry(i.file.as_path()).or_insert_with(|| items_at(&p.root, "HEAD", &i.file));
        let landed = match (was(i), committed.as_ref().and_then(|h| h.get(&i.id))) {
            (Some(a), Some(b)) => a != b,
            _ => true,
        };
        out.push((i, cover, landed));
    }
    out
}

/// Whether `body` names `path` as a whole token, not as part of a longer name.
fn names_path(body: &str, path: &str) -> bool {
    body.split(|c: char| c.is_whitespace() || "`,;:()'\"".contains(c)).any(|t| t.trim_end_matches('.') == path)
}

/// Whether a CHG approved by the owner cites the file `path`, as the `se/` records stood at
/// `rev`. Reading the records from a snapshot taken before a session keeps an agent from
/// approving its own change.
pub fn approves_path_at(root: &Path, rev: &str, path: &str) -> bool {
    git::files_at(root, rev, "se")
        .into_iter()
        .filter(|f| f.extension().is_some_and(|e| e == "md"))
        .filter_map(|f| git::show(root, rev, &f).map(|src| File::parse(f, &src).0))
        .flat_map(|f| f.items().cloned().collect::<Vec<_>>())
        .any(|i| i.id.prefix == "CHG" && approved(&i) && names_path(&i.body, path))
}

/// Whether a CHG approved by the owner cites the file `path`, as the records stand now.
pub fn approves_path(p: &Project, path: &str) -> bool {
    p.items().any(|i| i.id.prefix == "CHG" && approved(i) && names_path(&i.body, path))
}

/// Change-control findings: a baselined item changed with no record citing
/// it, a change already in git history whose citing record the owner has
/// not approved, an external change whose review in the ledger is missing
/// or failed, and a history walk that failed, which cannot show there are
/// no external changes. `check::check` runs this, so `se gate` judges a change
/// made outside se through the same findings as `se check` (STR-040).
pub fn findings(p: &Project) -> Vec<Finding> {
    let mut out = changed(p)
        .into_iter()
        .filter_map(|(i, cover, landed)| {
            let (code, message) = match cover {
                Cover::Uncited => (
                    "baselined-change",
                    format!("{} changed after the baseline; add a CHG or DEF that cites it", i.id),
                ),
                Cover::Unapproved if landed => (
                    "unapproved-change",
                    format!(
                        "{} changed after the baseline and the change is committed; the CHG or DEF citing it needs `approved: yes`",
                        i.id
                    ),
                ),
                _ => return None,
            };
            Some(Finding {
                severity: Severity::Error,
                code,
                item: Some(i.id.raw.clone()),
                file: i.file.clone(),
                line: i.line,
                message,
            })
        })
        .collect::<Vec<_>>();
    out.extend(review_findings(p));
    out
}

/// Whether `path` is product or test code: everything outside `se/`, the
/// records se itself keeps, is the code tree the gate builds and tests.
fn is_code(path: &Path) -> bool {
    !path.starts_with(SE_DIR)
}

/// One external change (STR-040): the commit, and whether its changed paths
/// could be read. A commit whose paths cannot be read is still an external
/// change — what it changed is unknown — and its finding says so instead of
/// claiming it changed product or test paths.
struct External {
    hash: String,
    subject: String,
    unreadable: bool,
}

/// Whether `subject` is the exact form a finished `se run` session writes for
/// a task in `se/tasks.md`: `feat(TSK-n): ...` or `test(TSK-n): ...`, with
/// the task's own id. A subject that merely mentions a task id, uses another
/// conventional-commit type, or names a task that is no task is not that form.
fn is_task_commit(p: &Project, subject: &str) -> bool {
    p.items()
        .filter(|t| t.id.prefix == "TSK")
        .any(|t| ["feat", "test"].iter().any(|k| subject.starts_with(&format!("{k}({}): ", t.id))))
}

/// The finding message for a history walk that failed: it names the baseline
/// and git's error, because a walk that cannot run cannot show there are no
/// external commits (STR-040).
fn walk_failed(tag: &str, err: &str) -> String {
    format!(
        "cannot walk the commits since the baseline {tag}: {err}; a failed walk cannot show there are no external changes, so their reviews in {LEDGER_FILE} cannot be checked"
    )
}

/// External changes (STR-040): the commits since the latest baseline that are
/// no task commits and changed product or test paths, or whose changed paths
/// cannot be read. Each owes a review like a task's. The commits since the
/// baseline are found by walking history — those reachable from HEAD and not
/// from the baseline tag — rather than the reflog, which a fresh clone
/// records none of and a fast-forward pull records as `pull:` lines. A walk
/// that fails cannot show there are no external commits, so it is returned
/// as the finding message for the failure, never swallowed as "no external
/// commits".
fn external_commits(p: &Project) -> (Vec<External>, Option<String>) {
    let Some(tag) = git::latest_baseline(&p.root) else { return (Vec::new(), None) };
    let commits = match git::log_since(&p.root, &tag) {
        Ok(cs) => cs,
        Err(e) => return (Vec::new(), Some(walk_failed(&tag, &e))),
    };
    let mut out = Vec::new();
    for c in commits {
        if is_task_commit(p, &c.subject) {
            continue;
        }
        // A root commit has no parent to diff against, and a diff that fails
        // cannot be read: either way what the commit changed is unknown.
        let paths = if c.parent.is_empty() { None } else { git::changed(&p.root, &c.parent, &c.hash).ok() };
        match paths {
            Some(ps) if ps.iter().any(|path| is_code(path)) => {
                out.push(External { hash: c.hash, subject: c.subject, unreadable: false });
            }
            None => out.push(External { hash: c.hash, subject: c.subject, unreadable: true }),
            // The paths read fine and no product or test path changed: not an
            // external change.
            Some(_) => {}
        }
    }
    (out, None)
}

/// Review findings for external changes: each is clear only while the ledger
/// holds a verdict for it that is not fail, under the key `EXT:<commit>`. A
/// history walk that failed is one too: it cannot show there are no external
/// changes to review, so it is reported instead of passing silently.
fn review_findings(p: &Project) -> Vec<Finding> {
    let (commits, walk_failed) = external_commits(p);
    let mut out: Vec<Finding> = commits
        .into_iter()
        .filter_map(|c| {
            let short = &c.hash[..c.hash.len().min(10)];
            let outside = if c.unreadable {
                format!("commit {short} ({}) was made outside a se session and its changed paths cannot be read", c.subject)
            } else {
                format!("commit {short} ({}) changed product or test paths outside a se session", c.subject)
            };
            let message = match review::external_verdict(&p.root, &c.hash).as_deref() {
                Some("fail") => format!(
                    "{outside}, and its latest review verdict is fail; re-review it and record a pass under the key EXT:{} (EXT:<commit>) in {LEDGER_FILE}",
                    c.hash
                ),
                Some(_) => return None,
                None => format!(
                    "{outside}; record its review in {LEDGER_FILE} under the key EXT:{} (EXT:<commit>) with verdict pass or pass-with-actions",
                    c.hash
                ),
            };
            Some(Finding {
                severity: Severity::Error,
                code: "unreviewed-change",
                item: None,
                file: PathBuf::from(LEDGER_FILE),
                line: 1,
                message,
            })
        })
        .collect();
    if let Some(message) = walk_failed {
        out.push(Finding {
            severity: Severity::Error,
            code: "history-unreadable",
            item: None,
            file: PathBuf::from(LEDGER_FILE),
            line: 1,
            message,
        });
    }
    out
}

/// Sets to todo every task that delivers a changed baselined item, and puts
/// its saved state back where a new task starts (CHG-052, STR-049), so the
/// work runs again instead of the runner answering done for the task and
/// starving the tasks after it. The state is cleared as a rewind to that
/// phase clears it — the open reason, the failure counters, the escalation
/// and the verified tree — while the locks and the session numbering are
/// kept, so an approved CHG naming a test still allows changing it. No work
/// is lost: a finished task whose `feat` commit is still pending is
/// committed first, as the run that stops commits it, and before its status
/// changes; only a finished, committed task then starts tracking its changes
/// from the current tree, while a blocked or waiting task keeps the tree it
/// started from. An owner command, as rewind is: it refuses to run inside a
/// session, and while a session of an affected task is open it refuses
/// naming that task, before anything is written.
pub fn reopen(p: &Project) -> Result<Vec<Id>, String> {
    // Read again under the lock: a report this waited for may have changed
    // the task files since `p` was loaded.
    gate::locked(&p.root, || reopen_locked(&Project::load(&p.root).map_err(|e| e.to_string())?))?
}

fn reopen_locked(p: &Project) -> Result<Vec<Id>, String> {
    if std::env::var_os("SE_ACTION").is_some() {
        return Err("reopen is an owner command; it cannot run inside a session".into());
    }
    let ids: Vec<Id> = changed(p).into_iter().map(|(i, _, _)| i.id.clone()).collect();
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut tasks: Vec<&Item> = p
        .items()
        .filter(|t| t.id.prefix == "TSK" && !t.is_retired() && t.ids("see").iter().any(|s| ids.contains(s)))
        .collect();
    tasks.sort_by(|a, b| a.id.cmp(&b.id));
    // Nothing is written while a session of an affected task is open: the
    // session's report would judge the reopening's own writes as tampering.
    for t in &tasks {
        if let Some(r) = runner::load_state(&p.root, &t.id.raw).and_then(|st| st.run) {
            return Err(format!("a session of {} is running ({}); report it first", t.id, r.id));
        }
    }
    // A task the change invalidates stands as done when it reads anything
    // but todo, or reads todo while its saved state stays finished, blocked
    // or waiting for review, as an earlier se could leave it.
    let stands_done = |t: &Item| {
        let state = runner::load_state(&p.root, &t.id.raw);
        t.get("status").is_some_and(|s| s.trim() != "todo")
            || state.is_some_and(|st| matches!(st.phase, Phase::Done | Phase::Blocked | Phase::Review))
    };
    let affected: Vec<&Item> = tasks.into_iter().filter(|t| stands_done(t)).collect();
    // The held-back commit is landed before anything is written: it holds
    // the task's own status and progress lines as they stood.
    for t in &affected {
        if let Some(mut st) = runner::load_state(&p.root, &t.id.raw) {
            runner::commit_pending(&p.root, t, &mut st)?;
            runner::save_state(&p.root, &st)?;
        }
    }
    let mut reopened = Vec::new();
    let mut progress = String::new();
    for f in &p.files {
        let mut file = f.clone();
        let mut dirty = false;
        for t in file.items_mut().filter(|t| t.id.prefix == "TSK") {
            if !affected.iter().any(|a| a.id == t.id) {
                continue;
            }
            let changed_items: Vec<String> =
                t.ids("see").into_iter().filter(|s| ids.contains(s)).map(|s| s.raw).collect();
            if let Some(mut st) = runner::load_state(&p.root, &t.id.raw) {
                let finished = st.phase == Phase::Done;
                st.phase = runner::start_phase(p, t);
                st.reason = None;
                st.run = None;
                st.writer_failures = 0;
                st.impl_failures = 0;
                st.review_failures = 0;
                st.escalated = false;
                st.verified = None;
                // A finished task owes nothing it already delivered, so its
                // change tracking starts from the tree as it stands; a
                // blocked or waiting task keeps the tree it started from,
                // so its uncommitted work still counts as its change.
                if finished {
                    st.start_tree = Some(git::snapshot(&p.root, runner::SNAP_EXCLUDES)?);
                }
                st.log.push(format!("owner reopened the task: {} changed", changed_items.join(", ")));
                runner::save_state(&p.root, &st)?;
            }
            t.set("status", "todo");
            reopened.push(t.id.clone());
            progress.push_str(&format!("- {} reopened: {}\n", t.id, t.title));
            dirty = true;
        }
        if dirty {
            std::fs::write(p.root.join(&f.path), file.render()).map_err(|e| e.to_string())?;
        }
    }
    if !progress.is_empty() {
        let prog = p.root.join(runner::PROGRESS_FILE);
        let prev = std::fs::read_to_string(&prog).unwrap_or_default();
        std::fs::write(&prog, format!("{prev}{progress}")).map_err(|e| e.to_string())?;
    }
    Ok(reopened)
}
