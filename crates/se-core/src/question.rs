//! Questions routed by involvement per system of interest.

use crate::item::{File, Id, Item, Segment};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Involvement {
    Owner,
    Agents,
}

const QUESTIONS: &str = "se/questions.md";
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
    let src = std::fs::read_to_string(root.join(QUESTIONS)).unwrap_or_else(|_| "# Questions\n".to_owned());
    File::parse(PathBuf::from(QUESTIONS), &src).0
}

fn save_file(root: &Path, f: &File) -> std::io::Result<()> {
    std::fs::create_dir_all(root.join("se"))?;
    std::fs::write(root.join(QUESTIONS), f.render())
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
    if text.trim().is_empty() || text.contains('\n') || node.trim().is_empty() {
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
        file: PathBuf::from(QUESTIONS),
        line: 0,
    };
    item.set("node", node.trim());
    f.segments.push(Segment::Item(item));
    save_file(root, &f).map_err(|e| e.to_string())?;
    Ok(id.raw)
}

pub fn answer_question(root: &Path, id: &str, text: &str) -> Result<(), String> {
    let want = Id::parse(id).ok_or_else(|| format!("'{id}' is not a question ID"))?;
    if text.trim().is_empty() || text.contains('\n') {
        return Err("an answer needs one line of text".into());
    }
    let mut f = load_file(root);
    let item = f.items_mut().find(|i| i.id == want).ok_or_else(|| format!("{id} does not exist"))?;
    item.set("answer", text.trim());
    save_file(root, &f).map_err(|e| e.to_string())
}
