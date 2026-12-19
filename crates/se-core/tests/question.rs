#![allow(non_snake_case)]

use se_core::question::{Elicitation, Involvement, Router};

#[test]
fn test_STR_032_child_question_waits_on_owner_while_others_continue() {
    let mut r = Router::new();
    r.set_involvement("child", Involvement::Owner);
    r.set_involvement("other", Involvement::Agents);
    let q = r.raise("child", "which protocol?");
    assert!(r.waiting_on_owner().contains(&q));
    assert!(r.can_proceed("other"));
}

#[test]
fn test_STR_032_agents_involvement_does_not_wait_on_owner() {
    let mut r = Router::new();
    r.set_involvement("child", Involvement::Agents);
    let q = r.raise("child", "which protocol?");
    assert!(!r.waiting_on_owner().contains(&q));
}

#[test]
fn test_STR_032_involvement_can_change() {
    let mut r = Router::new();
    r.set_involvement("child", Involvement::Agents);
    r.set_involvement("child", Involvement::Owner);
    let q = r.raise("child", "q");
    assert!(r.waiting_on_owner().contains(&q));
}

#[test]
fn test_STR_011_each_need_traces_to_answered_question() {
    let mut e = Elicitation::new();
    let q = e.ask("What should the system do when it fails?");
    e.answer(q, "Tell me at once");
    let n = e.record_need(q, "Notify on failure").unwrap();
    assert_eq!(e.traces_to(n), Some(q));
}

#[test]
fn test_STR_011_need_without_answer_is_refused() {
    let mut e = Elicitation::new();
    let q = e.ask("Anything else?");
    assert!(e.record_need(q, "Invented need").is_err());
}

#[test]
fn test_STR_012_validate_requires_playback() {
    let mut e = Elicitation::new();
    let q = e.ask("Why?");
    e.answer(q, "Because");
    let n = e.record_need(q, "A need").unwrap();
    assert!(e.validate(n).is_err());
    assert!(!e.is_validated(n));
    e.play_back(n);
    assert!(e.validate(n).is_ok());
    assert!(e.is_validated(n));
}
