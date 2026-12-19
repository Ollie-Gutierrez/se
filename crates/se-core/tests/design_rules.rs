#![allow(non_snake_case)]
//! Design constraints that are inspections, made mechanical: a violation fails the gate.

use std::path::{Path, PathBuf};

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            rust_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

fn sources(crate_dir: &str) -> Vec<PathBuf> {
    let mut v = vec![];
    rust_files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(crate_dir).join("src"), &mut v);
    v
}

#[test]
fn test_DR_002_git_runs_only_in_the_git_module() {
    let hits: Vec<String> = ["se-core", "se-cli"]
        .iter()
        .flat_map(|c| sources(c))
        .filter(|f| !f.ends_with("se-core/src/git.rs"))
        .filter(|f| std::fs::read_to_string(f).unwrap().contains("Command::new(\"git\")"))
        .map(|f| f.display().to_string())
        .collect();
    assert!(hits.is_empty(), "git is run outside the git module: {hits:#?}");
}

#[test]
fn test_DR_001_core_has_no_model_client() {
    let manifest = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml")).unwrap();
    for dep in ["reqwest", "hyper", "ureq", "isahc", "surf", "openai", "anthropic", "genai", "rig-core"] {
        assert!(!manifest.contains(dep), "se-core depends on {dep}");
    }
    for f in sources("se-core") {
        let text = std::fs::read_to_string(&f).unwrap();
        for host in ["api.anthropic.com", "api.openai.com", "generativelanguage.googleapis.com", "api.z.ai"] {
            assert!(!text.contains(host), "{} names the model endpoint {host}", f.display());
        }
    }
}
