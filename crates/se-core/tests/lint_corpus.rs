//! Lint corpus: `tests/lint/R<n>.txt`. Lines starting `-` must trigger the
//! file's rule, lines starting `+` must not. Optional tags before the text:
//! `[performance]` sets class, `[criteria]` lints the text as criteria,
//! `[constraint]` adds `constraint:`, `[NEED]`/`[EL]` change the item type.

use se_core::item::{Attr, Id, Item};
use se_core::lint::{SolutionTerms, lint_item};
use std::path::PathBuf;

fn item(tags: &[&str], text: &str) -> Item {
    let prefix = ["NEED", "EL"]
        .into_iter()
        .find(|p| tags.contains(p))
        .unwrap_or("SYR");
    let class = if tags.contains(&"performance") {
        "performance"
    } else {
        "functional"
    };
    let mut attrs = vec![Attr {
        key: "class".into(),
        value: class.into(),
        line: 2,
    }];
    let mut body = text.to_owned();
    if tags.contains(&"criteria") {
        attrs.push(Attr {
            key: "criteria".into(),
            value: text.into(),
            line: 3,
        });
        body = "The exporter shall write the export file to the selected path.".into();
    }
    if tags.contains(&"constraint") {
        attrs.push(Attr {
            key: "constraint".into(),
            value: "imposed by the customer".into(),
            line: 4,
        });
    }
    Item {
        id: Id::new(prefix, 1),
        title: "T".into(),
        attrs,
        body,
        file: "x.md".into(),
        line: 1,
    }
}

#[test]
fn corpus() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/lint");
    let terms = SolutionTerms::new(
        vec!["EL".into(), "IF".into(), "DR".into()],
        vec!["database".into(), "server".into()],
    );
    let mut failures = Vec::new();
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    files.sort();
    assert!(!files.is_empty());
    for f in files {
        let rule = f.file_stem().unwrap().to_string_lossy().into_owned();
        for line in std::fs::read_to_string(&f).unwrap().lines() {
            let (expect, rest) = match line.split_at_checked(2) {
                Some(("- ", r)) => (true, r),
                Some(("+ ", r)) => (false, r),
                _ => continue,
            };
            let mut tags = Vec::new();
            let mut text = rest;
            while let Some(r) = text.strip_prefix('[') {
                let (tag, after) = r.split_once(']').unwrap();
                tags.push(tag);
                text = after.trim_start();
            }
            let fs = lint_item(&item(&tags, text), &terms);
            let fired = fs.iter().any(|x| x.code == rule);
            if fired != expect {
                let msgs: Vec<_> = fs.iter().map(|x| x.message.as_str()).collect();
                failures.push(format!(
                    "{rule}: expected {} for {line:?}; got {msgs:?}",
                    if expect { "a finding" } else { "none" }
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
