use std::process::Command;

fn se(args: &[&str]) -> (i32, String, String) {
    let corpus = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/corpus");
    let out = Command::new(env!("CARGO_BIN_EXE_se")).args(args).env("SE_CORPUS", corpus).output().unwrap();
    (out.status.code().unwrap(), String::from_utf8(out.stdout).unwrap(), String::from_utf8(out.stderr).unwrap())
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
    assert_eq!(v["text"], "PR-2 Verify\n1 Define methods\n2 Collect evidence");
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

#[test]
#[allow(non_snake_case)]
fn test_IF_005_corpus_map_answers_topic_and_process_lookups() {
    // IF-005: a corpus directory (text, process file, section map) answers a
    // topic lookup with its marked pages and a process lookup with its text.
    let (code, out, _) = se(&["ref", "reviews", "--json"]);
    assert_eq!(code, 0);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["kind"], "topic");
    assert_eq!(v["from"], 2);
    assert_eq!(v["to"], 3);
    let text = v["text"].as_str().unwrap();
    assert!(text.contains("[p.2]") && text.contains("[p.3]"), "pages carry markers: {text}");
    assert!(text.contains("Review questions"), "{text}");

    let (code, out, _) = se(&["ref", "verification", "--json"]);
    assert_eq!(code, 0);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["kind"], "process");
    assert_eq!(v["text"], "PR-2 Verify\n1 Define methods\n2 Collect evidence");

    let (code, out, _) = se(&["ref"]);
    assert_eq!(code, 0);
    assert!(
        out.contains("reviews") && out.contains("processes: verification"),
        "the map lists what it can answer: {out}"
    );
}
