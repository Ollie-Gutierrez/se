//! Change control on baselined items: items that differ from the latest
//! baseline tag (`se/*`) need a new or changed CHG or DEF citing them. That
//! covers every baselined work product — requirements, design rules,
//! elements and decisions, whose kinds are not records. Once the changed text is in git history — a commit made outside se (STR-040),
//! or the commit a finished session leaves — that record must also be
//! approved, so an outside contribution passes the same review as agent work.
//! A commit that changed product or test paths with no `TSK-` task subject is
//! an external change, and it is clear only while the review ledger holds a
//! verdict for it under the key `EXT:<commit>` that is not fail.

use crate::check::{Finding, Severity};
use crate::git;
use crate::item::{File, Id, Item, first_word, render_item};
use crate::project::{Project, SE_DIR};
use crate::review;
use crate::runner::LEDGER_FILE;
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
/// not approved, and an external change whose review in the ledger is
/// missing or failed. `check::check` runs this, so `se gate` judges a change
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

/// One commit the repository's HEAD reflog records: its hash, its parent
/// and its subject line.
struct Logged {
    hash: String,
    parent: String,
    subject: String,
}

/// Commits the repository's HEAD reflog records, oldest first, read from
/// the repository's own files rather than a git run (STR-040). `git.rs` is
/// the only module that may run git (DR-002) and it offers no log walk, so
/// the walk reads the reflog, which holds the same data: every commit made
/// in the repository, with its hash, its parent and its subject. A
/// repository with no reflog — one cloned rather than made — records no
/// commits this way, so it also reports no external changes.
fn logged(root: &Path) -> Vec<Logged> {
    std::fs::read_to_string(root.join(".git/logs/HEAD"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let (head, what) = l.split_once('\t')?;
            let mut fields = head.split_whitespace();
            let parent = fields.next()?.to_owned();
            let hash = fields.next()?.to_owned();
            // Only a line a commit wrote carries a subject worth reporting;
            // checkouts, resets, merges and pulls move HEAD without one.
            let subject = what.strip_prefix("commit")?.split_once(':')?.1.trim().to_owned();
            Some(Logged { hash, parent, subject })
        })
        .collect()
}

/// The commit `tag` points at, read from the repository's refs rather than
/// a git run: the loose ref first, then packed-refs. An annotated tag points
/// at a tag object rather than a commit and is not resolved.
fn tagged(root: &Path, tag: &str) -> Option<String> {
    if let Ok(s) = std::fs::read_to_string(root.join(".git/refs/tags").join(tag)) {
        return Some(s.trim().to_owned());
    }
    std::fs::read_to_string(root.join(".git/packed-refs")).ok()?.lines().find_map(|l| {
        let (hash, name) = l.split_once(' ')?;
        (name == format!("refs/tags/{tag}")).then(|| hash.to_owned())
    })
}

/// External changes (STR-040): commits since the latest baseline that
/// changed product or test paths and whose subject carries no `TSK-` task
/// id, so `se run` did not make them. Each owes a review like a task's.
fn external_commits(p: &Project) -> Vec<Logged> {
    let Some(tag) = git::latest_baseline(&p.root) else { return Vec::new() };
    let Some(base) = tagged(&p.root, &tag) else { return Vec::new() };
    let commits = logged(&p.root);
    let Some(at) = commits.iter().rposition(|c| c.hash == base) else { return Vec::new() };
    commits
        .into_iter()
        .skip(at + 1)
        .filter(|c| !c.subject.contains("TSK-"))
        .filter(|c| match git::changed(&p.root, &c.parent, &c.hash) {
            Ok(ps) => ps.iter().any(|path| is_code(path)),
            Err(_) => true,
        })
        .collect()
}

/// Review findings for external changes: each is clear only while the ledger
/// holds a verdict for it that is not fail, under the key `EXT:<commit>`.
fn review_findings(p: &Project) -> Vec<Finding> {
    external_commits(p)
        .into_iter()
        .filter_map(|c| {
            let short = &c.hash[..c.hash.len().min(10)];
            let message = match review::external_verdict(&p.root, &c.hash).as_deref() {
                Some("fail") => format!(
                    "commit {short} ({}) changed product or test paths outside a se session and its latest review verdict is fail; re-review it and record a pass under the key EXT:{} (EXT:<commit>) in {LEDGER_FILE}",
                    c.subject, c.hash
                ),
                Some(_) => return None,
                None => format!(
                    "commit {short} ({}) changed product or test paths outside a se session; record its review in {LEDGER_FILE} under the key EXT:{} (EXT:<commit>) with verdict pass or pass-with-actions",
                    c.subject, c.hash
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
        .collect()
}

/// Sets to todo every task that delivers a changed baselined item.
pub fn reopen(p: &Project) -> std::io::Result<Vec<Id>> {
    let ids: Vec<Id> = changed(p).into_iter().map(|(i, _, _)| i.id.clone()).collect();
    let mut reopened = Vec::new();
    if ids.is_empty() {
        return Ok(reopened);
    }
    for f in &p.files {
        let mut file = f.clone();
        let mut dirty = false;
        for t in file.items_mut().filter(|t| t.id.prefix == "TSK") {
            if t.ids("see").iter().any(|s| ids.contains(s)) && t.get("status").is_some_and(|s| s.trim() != "todo") {
                t.set("status", "todo");
                reopened.push(t.id.clone());
                dirty = true;
            }
        }
        if dirty {
            std::fs::write(p.root.join(&f.path), file.render())?;
        }
    }
    Ok(reopened)
}
