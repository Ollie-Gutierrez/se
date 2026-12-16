//! Path globs relative to the project root: `*` and `?` within a segment, `**` across segments.

use regex::Regex;
use std::path::{Path, PathBuf};

pub fn to_regex(glob: &str) -> Regex {
    let mut re = String::from("^");
    let mut chars = glob.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '*' if chars.peek() == Some(&'*') => {
                chars.next();
                if chars.peek() == Some(&'/') {
                    chars.next();
                    re.push_str("(?:.*/)?");
                } else {
                    re.push_str(".*");
                }
            }
            '*' => re.push_str("[^/]*"),
            '?' => re.push_str("[^/]"),
            c => re.push_str(&regex::escape(&c.to_string())),
        }
    }
    re.push('$');
    Regex::new(&re).expect("glob regex")
}

/// Files under `root` matching `glob`, relative to `root`, sorted.
pub fn expand(root: &Path, glob: &str) -> Vec<PathBuf> {
    let re = to_regex(glob);
    // Walk only from the literal prefix of the glob.
    let literal: PathBuf = glob
        .split('/')
        .take_while(|s| !s.contains(['*', '?']))
        .collect();
    let start = if literal.as_os_str().is_empty() {
        root.to_path_buf()
    } else {
        root.join(&literal)
    };
    let mut out = Vec::new();
    let mut stack = vec![start];
    while let Some(p) = stack.pop() {
        if p.is_dir() {
            if let Ok(rd) = std::fs::read_dir(&p) {
                stack.extend(rd.flatten().map(|e| e.path()));
            }
        } else if let Ok(rel) = p.strip_prefix(root)
            && re.is_match(&rel.to_string_lossy())
        {
            out.push(rel.to_path_buf());
        }
    }
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::to_regex;

    #[test]
    fn glob_semantics() {
        let r = to_regex("se/.results/**/*.xml");
        assert!(r.is_match("se/.results/a.xml"));
        assert!(r.is_match("se/.results/full/x/a.xml"));
        assert!(!r.is_match("se/.results/a.xml.bak"));
        let s = to_regex("src/*.rs");
        assert!(s.is_match("src/a.rs") && !s.is_match("src/x/a.rs"));
    }
}
