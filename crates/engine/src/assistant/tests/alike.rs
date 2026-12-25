//! Names that are written otherwise in the question than in the meetings.

use super::library::Talk;
use super::*;

const SAID: &str = "\
Arun: Good morning.
Meena: Before Varshini signs the lease, I will order the desks.
Arun: Then Varshini and Nakul paint the hall.";

fn with_varshini() -> Bed {
    let b = bed();
    library::add(
        &b.store,
        &Talk {
            title: "App check",
            language: "en",
            said: SAID,
            summary: None,
        },
    );
    b
}

#[test]
fn a_misspelled_name_is_found_and_the_answer_says_so() {
    let mut b = with_varshini();
    b.expect(ANSWER, "She signs the lease.");
    let reply =
        b.ask("Could you please list what was discussed today regarding Vshani or someone I have talked about?");
    let material = &b.model.asked[0].1;
    assert!(material.contains("Before Varshini signs the lease"));
    assert!(material.contains("regarding Varshini or someone"));
    assert!(!material.contains("Vshani"), "{material}");
    assert!(reply.text.starts_with("I didn't find “vshani”."));
    assert!(reply.text.contains("“Varshini”") && reply.text.ends_with("signs the lease."));
}

#[test]
fn looking_more_closely_asks_the_question_before_again() {
    for again in [
        "Perhaps the most similar matching, but everything plays cross-check.",
        "That similar name may change anything, so please cross-check every meeting record. Even I can tell you like a spelling mistake.",
        "check again, it may be a typo",
    ] {
        let mut b = with_varshini();
        b.earlier = vec![
            message(MessageRole::Person, "What was discussed yesterday regarding Vshani?"),
            message(MessageRole::Assistant, "I did not find any mention of Vshani."),
            message(MessageRole::Person, "Perhaps something similar"),
            message(MessageRole::Assistant, "I did not find anything."),
        ];
        if !again.contains("every") {
            b.earlier[0].text = "What was discussed regarding Vshani?".into();
        }
        b.expect(ANSWER, "She signs the lease.");
        let reply = b.ask(again);
        let material = &b.model.asked[0].1;
        assert!(material.contains("Before Varshini signs"), "{again}");
        assert!(!material.contains("did not find"), "{again}");
        assert!(reply.changes.is_empty() && reply.text.contains("“Varshini”"));
    }
}

#[test]
fn a_name_that_was_said_is_left_alone() {
    let mut b = with_varshini();
    b.expect(ANSWER, "They paint the hall.");
    let reply = b.ask("What did we say about Varshini and Nakul?");
    assert_eq!(reply.text, "They paint the hall.");
    // Nobody with a name like this.
    b.earlier.clear();
    b.expect(ANSWER, "I did not find it.");
    let reply = b.ask("What did we say about Venkatesh?");
    assert_eq!(reply.text, "I did not find it.");
}

#[test]
fn a_question_that_follows_still_knows_the_name() {
    let mut b = with_varshini();
    b.expect(ANSWER, "She signs the lease.");
    b.ask("What did we say about Vshani?");
    b.expect(ANSWER, "She tests it.");
    let reply = b.ask("And what else did we say?");
    assert_eq!(reply.text, "She tests it.", "said once is enough");
    assert!(b.model.asked[0].1.contains("Then Varshini and Nakul"));
}

#[test]
fn correcting_the_spelling_of_an_answer_is_still_a_change() {
    let mut b = with_varshini();
    b.expect(ANSWER, "She completes teh form.");
    b.ask("What did we say about Varshini?");
    b.expect(REWORK, "She signs the lease.");
    let reply = b.ask("fix the spelling in it");
    assert_eq!(reply.text, "She signs the lease.");
}
