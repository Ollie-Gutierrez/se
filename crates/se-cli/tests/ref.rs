use std::process::Command;

fn se(args: &[&str]) -> (i32, String, String) {
    let corpus = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/corpus");
    let out = Command::new(env!("CARGO_BIN_EXE_se"))
        .args(args)
        .env("SE_CORPUS", corpus)
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

#[test]
fn topic_prints_header_and_marked_pages() {
    let (code, out, _) = se(&["ref", "reviews"]);
    assert_eq!(code, 0);
    assert!(out.starts_with("reviews: p.2 to p.3: Review questions [verification]"));
    assert!(out.contains("[p.2]\n Review purpose\n[p.3]\n Review questions"));
    assert!(!out.contains("Appendix"));
}

#[test]
fn process_json() {
    let (code, out, _) = se(&["ref", "verification", "--json"]);
    assert_eq!(code, 0);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["schema"], 1);
    assert_eq!(
        v["text"],
        "PR-2 Verify\n1 Define methods\n2 Collect evidence"
    );
}

#[test]
fn unknown_topic_is_usage_error() {
    let (code, _, err) = se(&["ref", "nope"]);
    assert_eq!(code, 2);
    assert!(err.contains("unknown topic 'nope'"));
}

#[test]
fn no_topic_lists_topics_and_processes() {
    let (code, out, _) = se(&["ref"]);
    assert_eq!(code, 0);
    assert!(out.contains("reviews") && out.contains("processes: verification"));
}
