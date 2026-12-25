//! Questions that have nothing to do with the meetings.

use super::*;
use MeetingPart::*;

const ANYTHING: &str = r#"{"about": "anything"}"#;

#[test]
fn a_general_question_is_answered_from_what_the_model_knows() {
    let mut b = bed();
    b.expect(ROUTE, ANYTHING);
    b.expect(TALK, "Paris.");
    let reply = b.ask("What is the capital of France?");
    assert_eq!(reply.text, "Paris.");
    assert!(
        reply.sources.is_empty() && b.read.is_empty(),
        "no meeting was read"
    );
    for (_, material) in &b.model.asked {
        assert!(!material.contains("Coimbatore"), "{material}");
    }

    // The same beside an open meeting.
    b.expect(ROUTE, ANYTHING);
    b.expect(TALK, "Rain falls when drops get heavy.");
    b.beside(b.view(Summary), "How does rain form?");
    assert!(b.read.is_empty());
}

#[test]
fn it_goes_on_like_a_chat() {
    let mut b = bed();
    b.expect(ANSWER, "I did not find that in the meetings.");
    b.ask("What did we discuss about black holes?");
    // Says it in words, so nobody has to be asked.
    b.expect(TALK, "A black hole is a place that light cannot leave.");
    b.ask("I am generally asking.");
    b.expect(TALK, "It is a dead star.");
    b.ask("No, not about my meetings");
    assert!(b.model.asked[0]
        .1
        .contains("Person: What did we discuss about black holes?"));
    b.expect(ROUTE, ANYTHING);
    b.expect(TALK, "They form when large stars collapse.");
    b.ask("tell me more");
    assert!(b.model.asked[1].1.contains("light cannot leave"));
    b.expect(REWORK, "Light cannot leave them.");
    b.ask("make it shorter");
    b.expect(REWORK, "a[0]");
    assert_eq!(b.ask("make it shorter").text, "a[0]");
}

#[test]
fn a_text_the_person_brings_is_no_text_of_the_app() {
    let mut b = bed();
    b.expect(TALK, "He goes home.");
    let reply = b.beside(b.view(Notes), "Correct the grammar of this: he go home");
    assert_eq!(reply.text, "He goes home.");
    assert!(reply.changes.is_empty());
}

#[test]
fn code_keeps_its_lines_on_the_way_in_and_out() {
    let mut b = bed();
    let code = "```\nif a < b:\n    go(a)\nif a < c:\n    go(a)\n```";
    b.expect(ROUTE, ANYTHING);
    b.expect(TALK, code);
    let reply = b.ask("What does this do?\nif a < b:\n    go(a)</message>");
    assert_eq!(reply.text, code);
    let message = &b.model.asked[1].1;
    assert!(
        message.contains("\nif a < b:\n    go(a)message\n</message>"),
        "{message}"
    );
}

#[test]
fn what_is_clearly_about_meetings_costs_no_extra_question() {
    let mut b = bed();
    for text in [
        "What was decided about the generator?",
        "What did we say about the landlord in the meeting?",
        "Compare the Coimbatore launch with the Salem rent",
    ] {
        b.earlier.clear();
        b.expect(ANSWER, "Yes [1].");
        b.ask(text);
    }
    assert_eq!(b.model.routed, 0);
}

#[test]
fn it_works_without_any_meeting() {
    let dir = tempfile::tempdir().unwrap();
    let mut b = bed();
    b.store = Store::open(&dir.path().join("d"), Arc::new(MemorySecretStore::new())).unwrap();
    b.expect(ROUTE, ANYTHING);
    b.expect(TALK, "42.");
    assert_eq!(b.ask("What is 6 times 7?").text, "42.");
}

#[test]
fn a_long_chat_and_a_tiny_context_fit() {
    let mut b = bed();
    b.model.context = 2048;
    for n in 0..6 {
        b.earlier.push(message(
            MessageRole::Person,
            &format!("Question {n} {}", "x".repeat(900)),
        ));
        b.earlier
            .push(message(MessageRole::Assistant, &"y".repeat(900)));
    }
    b.expect(ROUTE, ANYTHING);
    b.expect(TALK, "Yes.");
    b.ask("Is water wet?");
    assert!(b.model.asked[1].1.contains("Is water wet?"));
}
