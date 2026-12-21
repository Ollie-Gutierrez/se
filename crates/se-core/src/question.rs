//! Questions routed by involvement per system of interest.

use crate::item::{File, Id, Item, Segment, render_item};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Involvement {
    Owner,
    Agents,
}

pub const QUESTIONS_FILE: &str = "se/questions.md";
const INVOLVEMENT: &str = "se/involvement.md";

/// A question as stored in `se/questions.md`.
pub struct Question {
    pub id: String,
    pub node: String,
    pub text: String,
    pub answer: Option<String>,
}

impl Question {
    /// Whether the question waits on the owner given the involvement settings.
    pub fn waiting(&self, root: &Path) -> bool {
        self.answer.is_none() && involvement(root, &self.node) == Involvement::Owner
    }
}

fn read_involvement(root: &Path) -> Vec<(String, Involvement)> {
    let src = std::fs::read_to_string(root.join(INVOLVEMENT)).unwrap_or_default();
    src.lines()
        .filter_map(|l| {
            let (n, h) = l.trim_start_matches("- ").split_once(':')?;
            let how = match h.trim() {
                "owner" => Involvement::Owner,
                "agents" => Involvement::Agents,
                _ => return None,
            };
            Some((n.trim().to_owned(), how))
        })
        .collect()
}

/// Involvement of a system of interest; the owner unless set otherwise.
pub fn involvement(root: &Path, node: &str) -> Involvement {
    read_involvement(root).into_iter().find(|(n, _)| n == node).map_or(Involvement::Owner, |(_, h)| h)
}

pub fn set_involvement(root: &Path, node: &str, how: Involvement) -> std::io::Result<()> {
    let mut all = read_involvement(root);
    all.retain(|(n, _)| n != node);
    all.push((node.to_owned(), how));
    let mut out = String::from("# Involvement\n\n");
    for (n, h) in all {
        let h = if h == Involvement::Owner { "owner" } else { "agents" };
        out.push_str(&format!("- {n}: {h}\n"));
    }
    std::fs::create_dir_all(root.join("se"))?;
    std::fs::write(root.join(INVOLVEMENT), out)
}

fn load_file(root: &Path) -> File {
    let src = std::fs::read_to_string(root.join(QUESTIONS_FILE)).unwrap_or_else(|_| "# Questions\n".to_owned());
    File::parse(PathBuf::from(QUESTIONS_FILE), &src).0
}

fn save_file(root: &Path, f: &File) -> std::io::Result<()> {
    std::fs::create_dir_all(root.join("se"))?;
    std::fs::write(root.join(QUESTIONS_FILE), f.render())
}

pub fn questions(root: &Path) -> Vec<Question> {
    load_file(root)
        .items()
        .map(|i| Question {
            id: i.id.raw.clone(),
            node: i.get("node").unwrap_or("root").to_owned(),
            text: i.title.clone(),
            answer: i.get("answer").filter(|a| !a.trim().is_empty()).map(str::to_owned),
        })
        .collect()
}

/// Raise a question in a node; returns its id.
pub fn add_question(root: &Path, node: &str, text: &str) -> Result<String, String> {
    let multi = |s: &str| s.contains('\n') || s.contains('\r');
    if text.trim().is_empty() || multi(text) || node.trim().is_empty() || multi(node) {
        return Err("a question needs a node and one line of text".into());
    }
    let mut f = load_file(root);
    let num = f.items().map(|i| i.id.num).max().unwrap_or(0) + 1;
    let id = Id { prefix: "QST".into(), num, raw: format!("QST-{num}") };
    let mut item = Item {
        id: id.clone(),
        title: text.trim().to_owned(),
        attrs: vec![],
        body: String::new(),
        file: PathBuf::from(QUESTIONS_FILE),
        line: 0,
    };
    item.set("node", node.trim());
    f.segments.push(Segment::Item(item));
    save_file(root, &f).map_err(|e| e.to_string())?;
    Ok(id.raw)
}

pub fn answer_question(root: &Path, id: &str, text: &str) -> Result<(), String> {
    let want = Id::parse(id).ok_or_else(|| format!("'{id}' is not a question ID"))?;
    if text.trim().is_empty() || text.contains('\n') || text.contains('\r') {
        return Err("an answer needs one line of text".into());
    }
    let mut f = load_file(root);
    let item = f.items_mut().find(|i| i.id == want).ok_or_else(|| format!("{id} does not exist"))?;
    item.set("answer", text.trim());
    save_file(root, &f).map_err(|e| e.to_string())
}

/// The prose of the questions file: its content outside the items.
fn prose(f: &File) -> Vec<String> {
    f.segments
        .iter()
        .filter_map(|s| match s {
            Segment::Raw(r) => Some(r.trim().to_owned()),
            Segment::Item(_) => None,
        })
        .collect()
}

/// Whether `new` is `old` plus new questions and nothing else: the prose around
/// the questions unchanged, every existing question and its answer unchanged,
/// and each added item a question carrying no answer. `old` is the file's
/// content before a session, or `None` when the file did not exist.
pub fn additions_only(old: Option<&str>, new: &str) -> bool {
    let parse = |src: &str| File::parse(PathBuf::from(QUESTIONS_FILE), src);
    let (o, old_issues) = parse(old.unwrap_or("# Questions\n"));
    let (n, issues) = parse(new);
    // Parse issues (such as a duplicate attribute dropped from an item) hide changes.
    if !old_issues.is_empty() || !issues.is_empty() || prose(&o) != prose(&n) {
        return false;
    }
    let dup_key = |i: &Item| i.attrs.iter().enumerate().any(|(k, a)| i.attrs[..k].iter().any(|b| b.key == a.key));
    if n.items().any(dup_key) {
        return false;
    }
    let old_items: Vec<&Item> = o.items().collect();
    let new_items: Vec<&Item> = n.items().collect();
    let mut seen: Vec<&Id> = Vec::new();
    for j in &new_items {
        if seen.contains(&&j.id) {
            return false; // an ID may not be duplicated
        }
        seen.push(&j.id);
    }
    for i in &old_items {
        match new_items.iter().find(|j| j.id == i.id) {
            Some(j) if render_item(j) == render_item(i) => {}
            _ => return false, // an existing question or its answer changed
        }
    }
    // Each added item must look as `se question add` writes it: a QST with a
    // title, a `node:` and nothing else.
    let added: Vec<&&Item> = new_items.iter().filter(|j| !old_items.iter().any(|i| i.id == j.id)).collect();
    !added.is_empty()
        && added.iter().all(|j| {
            j.id.prefix == "QST"
                && !j.title.trim().is_empty()
                && j.body.trim().is_empty()
                && j.attrs.len() == 1
                && j.attrs[0].key == "node"
                && !j.attrs[0].value.trim().is_empty()
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = "# Questions\n\n## QST-1 What range of values?\nnode: root\n";

    #[test]
    fn additions_only_accepts_only_new_questions() {
        assert!(additions_only(None, "# Questions\n\n## QST-1 Which format?\nnode: engine\n"));
        assert!(additions_only(
            Some(ONE),
            "# Questions\n\n## QST-1 What range of values?\nnode: root\n\n## QST-2 Which format?\nnode: engine\n"
        ));
        // Whitespace the writer normalises does not count as a change.
        assert!(additions_only(
            Some("# Questions\n\n\n## QST-1 What range of values?\nnode:  root\n"),
            &format!("{ONE}\n## QST-2 Which format?\nnode: engine\n")
        ));
    }

    #[test]
    fn additions_only_rejects_every_other_change() {
        // A reworded question, and one moved to another node.
        assert!(!additions_only(Some(ONE), "# Questions\n\n## QST-1 What range, really?\nnode: root\n"));
        assert!(!additions_only(Some(ONE), "# Questions\n\n## QST-1 What range of values?\nnode: engine\n"));
        // An answer, and a question added with one.
        assert!(!additions_only(Some(ONE), "# Questions\n\n## QST-1 What range of values?\nnode: root\nanswer: any\n"));
        assert!(!additions_only(
            Some(ONE),
            "# Questions\n\n## QST-1 What range of values?\nnode: root\n\n## QST-2 Which format?\nanswer: any\n"
        ));
        // A question removed, prose rewritten, a file emptied.
        assert!(!additions_only(Some(ONE), "# Questions\n"));
        assert!(!additions_only(Some(ONE), "# Questions asked\n\n## QST-1 What range of values?\nnode: root\n"));
        assert!(!additions_only(Some(ONE), ""));
    }

    const ANSWERED: &str = "# Questions\n\n## QST-1 What range of values?\nnode: root\nanswer: 0 to 9\n";

    #[test]
    fn additions_only_rejects_duplicate_attributes() {
        assert!(!additions_only(
            Some(ANSWERED),
            "# Questions\n\n## QST-1 What range of values?\nnode: root\nanswer: 0 to 9\nanswer: forged\n"
        ));
        assert!(!additions_only(Some(ONE), "# Questions\n\n## QST-1 What range of values?\nnode: root\nnode: other\n"));
        assert!(!additions_only(Some(ONE), &format!("{ONE}\n## QST-2 Which format?\nnode: a\nnode: b\n")));
    }

    #[test]
    fn additions_only_rejects_duplicate_ids_and_non_questions() {
        assert!(!additions_only(Some(ONE), &format!("{ONE}\n## QST-1 Again?\nnode: root\n")));
        assert!(!additions_only(Some(ONE), &format!("{ONE}\n## QST-01 Again?\nnode: root\n")));
        assert!(!additions_only(Some(ONE), &format!("{ONE}\n## STR-9 Not a question\nnode: root\n")));
    }

    #[test]
    fn additions_only_requires_a_plain_new_question() {
        // Creating the file with no question is not an addition.
        assert!(!additions_only(None, "# Questions\n"));
        assert!(!additions_only(Some(ONE), ONE));
        // Blank answer lines, missing node, a body.
        assert!(!additions_only(Some(ONE), &format!("{ONE}\n## QST-2 Which format?\nnode: a\nanswer:\n")));
        assert!(!additions_only(Some(ONE), &format!("{ONE}\n## QST-2 Which format?\nnode: a\nanswer:   \n")));
        assert!(!additions_only(Some(ONE), &format!("{ONE}\n## QST-2 Which format?\n")));
        assert!(!additions_only(Some(ONE), &format!("{ONE}\n## QST-2 Which format?\nnode: a\n\nSome body.\n")));
    }
}
