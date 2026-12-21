//! Loading a project's `se/` tree: the root node, its sub-nodes and the
//! child systems of interest, each holding its own `se/` (spec 7.2).

use crate::item::{File, Id, Item, ParseIssue};
use crate::schema::{NON_ITEM_DIRS, NON_ITEM_FILES};
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

pub const SE_DIR: &str = "se";

pub struct Project {
    /// Directory containing `se/`.
    pub root: PathBuf,
    pub files: Vec<File>,
    pub parse_issues: Vec<(PathBuf, ParseIssue)>,
}

/// Walks up from `start` to the first directory containing `se/`.
pub fn find_root(start: &Path) -> Option<PathBuf> {
    start.ancestors().find(|d| d.join(SE_DIR).is_dir()).map(Path::to_path_buf)
}

impl Project {
    pub fn load(root: &Path) -> io::Result<Project> {
        let mut paths = Vec::new();
        collect(&root.join(SE_DIR), &mut paths)?;
        // Child systems of interest: sub-directories holding their own `se/`.
        let mut children = Vec::new();
        systems(root, root, &mut children)?;
        for child in &children {
            collect(&root.join(child).join(SE_DIR), &mut paths)?;
        }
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
        Ok(Project { root: root.to_path_buf(), files, parse_issues })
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

    /// Node an item belongs to: `root`, the path under `se/nodes/`, or the
    /// child system of interest whose own `se/` tree holds it, e.g. `engine`.
    pub fn node_of(path: &Path) -> String {
        let parts: Vec<_> = path.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
        // Directories before `se/` hold a child system of interest's own tree.
        let (system, tail) = match parts.iter().position(|p| p.as_str() == SE_DIR) {
            Some(0) => (None, &parts[1..]),
            Some(at) => (Some(parts[..at].join("/")), &parts[at + 1..]),
            None => (None, &parts[..]),
        };
        let names: Vec<&str> = tail.windows(2).filter(|w| w[0] == "nodes").map(|w| w[1].as_str()).collect();
        match (system, names.is_empty()) {
            (None, true) => "root".to_owned(),
            (None, false) => names.join("/"),
            (Some(s), true) => s,
            (Some(s), false) => format!("{s}/{}", names.join("/")),
        }
    }

    /// The child system of interest an item's file belongs to: `Some("engine")`
    /// for `engine/se/requirements.md`, `None` for the root's own tree
    /// (including its `se/nodes/` sub-nodes).
    pub fn child_of(path: &Path) -> Option<String> {
        let parts: Vec<_> = path.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
        match parts.iter().position(|p| p.as_str() == SE_DIR) {
            Some(at) if at > 0 => Some(parts[..at].join("/")),
            _ => None,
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
        let max = self.items().filter(|i| i.id.prefix == prefix).map(|i| i.id.num).max().unwrap_or(0);
        Id::new(prefix, max + 1)
    }
}

/// Child systems of interest under `dir`: sub-directories holding their own
/// `se/` (e.g. `engine/se/`), named by their path relative to the project
/// `root`. The same decomposition applies within a child, so discovery
/// recurses into every system it finds.
fn systems(root: &Path, dir: &Path, out: &mut Vec<String>) -> io::Result<()> {
    for e in std::fs::read_dir(dir)? {
        let p = e?.path();
        let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if !p.is_dir() || name.starts_with('.') || name == SE_DIR {
            continue;
        }
        if p.join(SE_DIR).is_dir() {
            let child: Vec<String> = p
                .strip_prefix(root)
                .unwrap_or(&p)
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect();
            out.push(child.join("/"));
            systems(root, &p, out)?;
        }
    }
    Ok(())
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    for e in std::fs::read_dir(dir)? {
        let p = e?.path();
        let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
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

/// A fresh unique path under the environment temporary directory, named
/// `se-<prefix>-<stamp>-<pid>` so concurrent callers never collide: the
/// crate's unit tests build their scratch projects in it, and `git.rs`
/// builds its throwaway index the same way.
pub fn scratch_dir(prefix: &str) -> PathBuf {
    static NEXT_ID: AtomicU64 = AtomicU64::new(0);
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("unix clock").as_nanos();
    std::env::temp_dir().join(format!("se-{prefix}-{stamp}-{id}-{}", std::process::id()))
}

/// The unit tests' counterpart of the guard `tests/common` gives the
/// integration tests: unit tests cannot reach `tests/common`, so the crate
/// carries the guard itself (DR-007).
#[cfg(test)]
pub(crate) mod test_common {
    use std::path::{Path, PathBuf};

    /// Owns a fresh unique directory under the environment temporary
    /// directory; `Drop` removes it, nested files and directories included,
    /// when the test ends, pass or fail, so a panicking test leaves nothing
    /// behind.
    pub(crate) struct TempProject {
        path: PathBuf,
    }

    impl TempProject {
        /// Creates a fresh unique directory named after `prefix`.
        pub(crate) fn new(prefix: &str) -> Self {
            let path = super::scratch_dir(prefix);
            std::fs::create_dir_all(&path).expect("unique test directory");
            Self { path }
        }

        /// Path of the directory the guard owns.
        pub(crate) fn path(&self) -> &Path {
            &self.path
        }
    }

    impl Drop for TempProject {
        /// Removes the directory the guard owns: the test ends, pass or fail.
        fn drop(&mut self) {
            if let Err(e) = std::fs::remove_dir_all(&self.path) {
                eprintln!("cannot remove {}: {e}", self.path.display());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use super::test_common::TempProject;

    #[test]
    fn node_names_from_paths() {
        assert_eq!(Project::node_of(Path::new("se/needs.md")), "root");
        assert_eq!(Project::node_of(Path::new("se/nodes/engine/nodes/render/design.md")), "engine/render");
        assert_eq!(Project::node_dir("engine/render"), PathBuf::from("se/nodes/engine/nodes/render"));
        assert_eq!(Project::node_of(Path::new("engine/se/requirements.md")), "engine");
        assert_eq!(Project::node_of(Path::new("engine/pump/se/requirements.md")), "engine/pump");
        assert_eq!(Project::node_of(Path::new("engine/se/nodes/render/design.md")), "engine/render");
        assert_eq!(Project::child_of(Path::new("engine/se/requirements.md")).as_deref(), Some("engine"));
        assert_eq!(Project::child_of(Path::new("engine/pump/se/needs.md")).as_deref(), Some("engine/pump"));
        assert_eq!(Project::child_of(Path::new("se/nodes/engine/needs.md")), None);
        assert_eq!(Project::child_of(Path::new("se/needs.md")), None);
    }

    #[test]
    fn loads_child_systems_of_interest() {
        let dir = TempProject::new("systems");
        for d in ["se", "engine/se/nodes/render", "engine/pump/se", "bus/se", "src"] {
            std::fs::create_dir_all(dir.path().join(d)).unwrap();
        }
        let file = |p: &str, src: &str| std::fs::write(dir.path().join(p), src).unwrap();
        file("se/requirements.md", "# R\n\n## SYR-001 Parent\nfrom: STR-001\nclass: functional\n");
        file("engine/se/requirements.md", "# R\n\n## SSR-001 Engine input\nfrom: SYR-001\n");
        file("engine/se/nodes/render/design.md", "# D\n\n## DR-001 Render\nfrom: SYR-001\n");
        file("engine/pump/se/requirements.md", "# R\n\n## SSR-002 Pump input\nfrom: SYR-001\n");
        file("bus/se/requirements.md", "# R\n\n## SSR-003 Bus input\nfrom: SYR-001\n");
        file("src/main.rs", "fn main() {}\n");

        let p = Project::load(dir.path()).unwrap();
        let nodes: Vec<String> = p.items().map(|i| Project::node_of(&i.file)).collect();
        assert_eq!(nodes, ["bus", "engine/pump", "engine/render", "engine", "root"].map(str::to_owned));
        assert!(p.get(&Id::parse("SSR-001").unwrap()).is_some());
        assert!(p.get(&Id::parse("SSR-003").unwrap()).is_some());
    }
}
