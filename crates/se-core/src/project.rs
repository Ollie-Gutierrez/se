//! Loading a project's `se/` tree: the root node and child nodes (spec 7.2).

use crate::item::{File, Id, Item, ParseIssue};
use crate::schema::{NON_ITEM_DIRS, NON_ITEM_FILES};
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

pub const SE_DIR: &str = "se";

pub struct Project {
    /// Directory containing `se/`.
    pub root: PathBuf,
    pub files: Vec<File>,
    pub parse_issues: Vec<(PathBuf, ParseIssue)>,
}

/// Walks up from `start` to the first directory containing `se/`.
pub fn find_root(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .find(|d| d.join(SE_DIR).is_dir())
        .map(Path::to_path_buf)
}

impl Project {
    pub fn load(root: &Path) -> io::Result<Project> {
        let mut paths = Vec::new();
        collect(&root.join(SE_DIR), &mut paths)?;
        paths.sort();
        let mut files = Vec::new();
        let mut parse_issues = Vec::new();
        for p in paths {
            let src = std::fs::read_to_string(&p)?;
            let rel = p.strip_prefix(root).unwrap_or(&p).to_path_buf();
            let (f, issues) = File::parse(rel.clone(), &src);
            parse_issues.extend(issues.into_iter().map(|i| (rel.clone(), i)));
            files.push(f);
        }
        Ok(Project {
            root: root.to_path_buf(),
            files,
            parse_issues,
        })
    }

    pub fn items(&self) -> impl Iterator<Item = &Item> {
        self.files.iter().flat_map(File::items)
    }

    /// First definition of each ID (duplicates are reported by `se check`).
    pub fn index(&self) -> HashMap<&Id, &Item> {
        let mut m = HashMap::new();
        for i in self.items() {
            m.entry(&i.id).or_insert(i);
        }
        m
    }

    pub fn get(&self, id: &Id) -> Option<&Item> {
        self.items().find(|i| &i.id == id)
    }

    /// Node an item belongs to: `root`, or the path under `se/nodes/`, e.g. `engine/render`.
    pub fn node_of(path: &Path) -> String {
        let parts: Vec<_> = path
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect();
        let names: Vec<&str> = parts
            .windows(2)
            .filter(|w| w[0] == "nodes")
            .map(|w| w[1].as_str())
            .collect();
        if names.is_empty() {
            "root".to_owned()
        } else {
            names.join("/")
        }
    }

    /// Directory of a node's item files, relative to the project root.
    pub fn node_dir(node: &str) -> PathBuf {
        let mut p = PathBuf::from(SE_DIR);
        if node != "root" {
            for n in node.split('/') {
                p.push("nodes");
                p.push(n);
            }
        }
        p
    }

    pub fn next_id(&self, prefix: &str) -> Id {
        let max = self
            .items()
            .filter(|i| i.id.prefix == prefix)
            .map(|i| i.id.num)
            .max()
            .unwrap_or(0);
        Id::new(prefix, max + 1)
    }
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    for e in std::fs::read_dir(dir)? {
        let p = e?.path();
        let name = p
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        if p.is_dir() {
            if name == "nodes" {
                for n in std::fs::read_dir(&p)? {
                    collect(&n?.path(), out)?;
                }
            } else if !NON_ITEM_DIRS.contains(&name.as_str()) && !name.starts_with('.') {
                collect(&p, out)?;
            }
        } else if name.ends_with(".md") && !NON_ITEM_FILES.contains(&name.as_str()) {
            out.push(p);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn node_names_from_paths() {
        assert_eq!(Project::node_of(Path::new("se/needs.md")), "root");
        assert_eq!(
            Project::node_of(Path::new("se/nodes/engine/nodes/render/design.md")),
            "engine/render"
        );
        assert_eq!(
            Project::node_dir("engine/render"),
            PathBuf::from("se/nodes/engine/nodes/render")
        );
    }
}
