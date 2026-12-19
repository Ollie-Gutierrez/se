#![allow(non_snake_case)]
//! IF-006: the command line is a seam over the core library. It may parse
//! arguments and shape output; every core behaviour it offers must come from
//! `se_core`, and it must have no means of its own to do the core's work.

use std::path::{Path, PathBuf};

fn crate_dir(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(name)
}

fn rust_sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            rust_sources(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// The source minus comments and literals, so identifiers are matched as code,
/// not as words in help text.
fn code_only(src: &str) -> String {
    let b: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < b.len() {
        match (b[i], b.get(i + 1)) {
            ('/', Some('/')) => {
                while i < b.len() && b[i] != '\n' {
                    i += 1;
                }
            }
            ('/', Some('*')) => {
                i += 2;
                while i < b.len() && !(b[i] == '*' && b.get(i + 1) == Some(&'/')) {
                    i += 1;
                }
                i = (i + 2).min(b.len());
                out.push(' ');
            }
            ('"', _) | ('\'', _) => {
                let quote = b[i];
                i += 1;
                while i < b.len() && b[i] != quote {
                    i += if b[i] == '\\' { 2 } else { 1 };
                }
                i += 1;
                out.push(' ');
            }
            _ => {
                out.push(b[i]);
                i += 1;
            }
        }
    }
    out
}

/// The dependency names of a Cargo manifest.
fn dependencies(manifest: &str) -> Vec<String> {
    let mut out = vec![];
    let mut in_deps = false;
    for l in manifest.lines() {
        if l.trim_start().starts_with('[') {
            in_deps = l.trim() == "[dependencies]";
            continue;
        }
        if in_deps {
            // `name = ...` or the dotted form `name.workspace = true`.
            if let Some(name) = l.split('=').next().and_then(|k| k.split('.').next()).map(str::trim) {
                if !name.is_empty() {
                    out.push(name.to_owned());
                }
            }
        }
    }
    out
}

/// Whether the source references `crate::<module>` as a path, not a longer name.
fn uses_module(src: &str, module: &str) -> bool {
    let needle = format!("crate::{module}");
    let mut from = 0;
    while let Some(i) = src[from..].find(needle.as_str()) {
        let end = from + i + needle.len();
        if !src[end..].chars().next().is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
            return true;
        }
        from = end;
    }
    false
}

/// Whether `module` is used by a core source the command line reaches by name.
fn reached_through(stem: &str, src: &str, module: &str, words: &[&str]) -> bool {
    stem != module && words.contains(&stem) && uses_module(src, module)
}

#[test]
fn test_IF_006_command_line_reaches_core_behaviour_through_the_library() {
    let cli = crate_dir("se-cli");
    let main = code_only(&std::fs::read_to_string(cli.join("src/main.rs")).unwrap());

    // No logic of its own: the CLI runs no process and holds no parser, and the
    // only crates it may take are the argument parser, JSON output and the core.
    assert!(!main.contains("Command::new"), "the command line starts a process itself");
    let manifest = std::fs::read_to_string(cli.join("Cargo.toml")).unwrap();
    let deps = dependencies(&manifest);
    assert!(deps.contains(&"se-core".to_owned()), "the command line does not link the core library");
    for d in &deps {
        assert!(
            ["clap", "se-core", "serde", "serde_json"].contains(&d.as_str()),
            "se-cli depends on {d}: core work belongs in se-core"
        );
    }

    // Every core behaviour is behind the seam: each public module of the library
    // is called by name from the command line, or is used by a module it calls.
    let lib = std::fs::read_to_string(crate_dir("se-core").join("src/lib.rs")).unwrap();
    let mods: Vec<String> = lib
        .lines()
        .filter_map(|l| l.trim().strip_prefix("pub mod "))
        .map(|s| s.trim_end_matches(';').to_owned())
        .collect();
    assert!(!mods.is_empty(), "no public modules found in lib.rs");
    let words: Vec<&str> = main.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).collect();
    let mut files = vec![];
    rust_sources(&crate_dir("se-core").join("src"), &mut files);
    let mut sources = vec![];
    for f in &files {
        let stem = f.file_stem().unwrap().to_str().unwrap().to_owned();
        sources.push((stem, std::fs::read_to_string(f).unwrap()));
    }
    for m in &mods {
        let called = words.contains(&m.as_str());
        let through = sources.iter().any(|(stem, src)| reached_through(stem, src, m, &words));
        assert!(called || through, "the command line neither calls {m} nor reaches it through a module it calls");
    }
}
