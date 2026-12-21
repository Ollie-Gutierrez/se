//! Adapter tools for questions and review packets (STR-032, STR-027).
#![allow(non_snake_case)]

use std::path::PathBuf;

fn adapter(file: &str) -> String {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../adapters/maki").join(file);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

#[test]
fn test_STR_032_adapter_routes_questions_by_system() {
    let core = adapter("lua/se/core.lua");
    for f in ["waiting_on_owner", "can_continue"] {
        assert!(core.contains(&format!("function M.{f}")), "core.lua lacks {f}");
    }
    let se = adapter("lua/se.lua");
    assert!(se.contains("name = \"se_ask\""), "se.lua registers no se_ask tool, the question tool the protocol names");
}

#[test]
fn test_STR_027_adapter_checks_gates_with_review_records() {
    let core = adapter("lua/se/core.lua");
    assert!(core.contains("function M.check_gates"), "core.lua lacks check_gates");
    let se = adapter("lua/se.lua");
    assert!(se.contains("name = \"se_review\""), "se.lua registers no se_review tool");
    assert!(se.contains("\"review\""), "se_review does not call `se review`");
}
