//! Structured item writes (`se item`). The only way agents change items:
//! every edit is checked against the whole project before it is written.

use crate::check::{self, Finding, Severity};
use crate::item::{File, Id, Item, Segment};
use crate::project::Project;
use crate::schema;
use std::collections::HashSet;
use std::fmt;
use std::path::PathBuf;

#[derive(Debug, Default)]
pub struct Changes {
    pub title: Option<String>,
    pub set: Vec<(String, String)>,
    pub unset: Vec<String>,
    pub body: Option<String>,
}

#[derive(Debug)]
pub enum Edit {
    Add {
        prefix: String,
        node: String,
        changes: Changes,
    },
    Update {
        id: Id,
        changes: Changes,
    },
    Retire {
        id: Id,
        reason: String,
    },
}

#[derive(Debug)]
pub enum Error {
    Usage(String),
    /// The edit would introduce these errors; nothing was written.
    Rejected(Vec<Finding>),
    Io(std::io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Usage(m) => f.write_str(m),
            Error::Rejected(fs) => write!(f, "rejected, nothing written: {} error(s)", fs.len()),
            Error::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for Error {}

pub struct Applied {
    pub id: Id,
    pub file: PathBuf,
    /// Warnings and gaps on the edited item after the edit.
    pub findings: Vec<Finding>,
}

const RESERVED: &[&str] = &["retired"];

fn validate_changes(c: &Changes) -> Result<(), Error> {
    let key_ok = |k: &str| {
        k.chars().next().is_some_and(|c| c.is_ascii_lowercase())
            && k.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    };
    for (k, v) in &c.set {
        if !key_ok(k) {
            return Err(Error::Usage(format!(
                "attribute key '{k}' must be lowercase letters, digits and '-'"
            )));
        }
        if RESERVED.contains(&k.as_str()) {
            return Err(Error::Usage(format!(
                "'{k}' is set by `se item retire`, not by --set"
            )));
        }
        if v.contains('\n') {
            return Err(Error::Usage(format!(
                "attribute '{k}' must be one line; put detail in the body"
            )));
        }
    }
    if c.title.as_deref().is_some_and(|t| t.contains('\n')) {
        return Err(Error::Usage("title must be one line".into()));
    }
    Ok(())
}

fn apply_changes(item: &mut Item, c: &Changes) {
    if let Some(t) = &c.title {
        item.title = t.trim().to_owned();
    }
    for k in &c.unset {
        item.unset(k);
    }
    for (k, v) in &c.set {
        if v.trim().is_empty() {
            item.unset(k);
        } else {
            item.set(k, v.trim());
        }
    }
    if let Some(b) = &c.body {
        item.body = b.trim().to_owned();
    }
}

fn heading_for(file: &str) -> String {
    let stem = file.trim_end_matches(".md");
    let mut c = stem.chars();
    c.next().map_or(String::new(), |f| {
        format!("# {}{}", f.to_uppercase(), c.as_str())
    })
}

fn key(f: &Finding) -> (String, Option<String>, String) {
    (f.code.to_owned(), f.item.clone(), f.message.clone())
}

pub fn apply(p: &Project, edit: Edit) -> Result<Applied, Error> {
    let mut files = p.files.clone();
    let (id, path) = match &edit {
        Edit::Add {
            prefix,
            node,
            changes,
        } => {
            validate_changes(changes)?;
            let kind = schema::kind(prefix)
                .ok_or_else(|| Error::Usage(format!("unknown prefix '{prefix}'")))?;
            let id = p.next_id(prefix);
            let path = Project::node_dir(node).join(kind.file);
            let mut item = Item {
                id: id.clone(),
                title: String::new(),
                attrs: vec![],
                body: String::new(),
                file: path.clone(),
                line: 0,
            };
            apply_changes(&mut item, changes);
            match files.iter_mut().find(|f| f.path == path) {
                Some(f) => f.segments.push(Segment::Item(item)),
                None => files.push(File {
                    path: path.clone(),
                    segments: vec![Segment::Raw(heading_for(kind.file)), Segment::Item(item)],
                }),
            }
            (id, path)
        }
        Edit::Update { id, changes } => {
            validate_changes(changes)?;
            let item = find(&mut files, id)?;
            apply_changes(item, changes);
            (item.id.clone(), item.file.clone())
        }
        Edit::Retire { id, reason } => {
            if reason.trim().is_empty() || reason.contains('\n') {
                return Err(Error::Usage("retire needs a one-line --reason".into()));
            }
            let item = find(&mut files, id)?;
            item.set("retired", reason.trim());
            (item.id.clone(), item.file.clone())
        }
    };

    // Re-parse the edited file so findings carry real line numbers.
    if let Some(f) = files.iter_mut().find(|f| f.path == path) {
        *f = File::parse(path.clone(), &f.render()).0;
    }
    let after = Project {
        root: p.root.clone(),
        files,
        parse_issues: p.parse_issues.clone(),
    };
    let before: HashSet<_> = check::check(p, false).iter().map(key).collect();
    let now = check::check(&after, false);
    let terms = crate::lint::SolutionTerms::from_semp(
        &crate::semp::Semp::load(&p.root).map_err(Error::Io)?,
    );
    let lint_of = |proj: &Project| {
        proj.get(&id)
            .map(|i| crate::lint::lint_item(i, &terms))
            .unwrap_or_default()
    };
    let lint_before: HashSet<_> = lint_of(p).iter().map(key).collect();
    let lint_now = lint_of(&after);
    let introduced: Vec<Finding> = now
        .iter()
        .chain(lint_now.iter().filter(|f| !lint_before.contains(&key(f))))
        .filter(|f| f.severity == Severity::Error && !before.contains(&key(f)))
        .cloned()
        .collect();
    if !introduced.is_empty() {
        return Err(Error::Rejected(introduced));
    }

    let file = after
        .files
        .iter()
        .find(|f| f.path == path)
        .expect("edited file present");
    let full = p.root.join(&path);
    if let Some(dir) = full.parent() {
        std::fs::create_dir_all(dir).map_err(Error::Io)?;
    }
    std::fs::write(&full, file.render()).map_err(Error::Io)?;
    let findings = check::check(&after, true)
        .into_iter()
        .filter(|f| f.item.as_deref() == Some(id.raw.as_str()))
        .chain(
            lint_now
                .into_iter()
                .filter(|f| f.severity != Severity::Error),
        )
        .collect();
    let id = after.get(&id).map_or(id, |i| i.id.clone());
    Ok(Applied {
        id,
        file: path,
        findings,
    })
}

fn find<'a>(files: &'a mut [File], id: &Id) -> Result<&'a mut Item, Error> {
    files
        .iter_mut()
        .flat_map(|f| f.items_mut())
        .find(|i| &i.id == id)
        .ok_or_else(|| Error::Usage(format!("{id} does not exist")))
}
