//! What small models really answer, and requests that need no model at all.

use super::*;

const UNDERSTAND: &str = "You read what a person wants done";
const TITLES: &str = "You give recorded meetings titles";
const TITLE: &str = "You give a recorded meeting a title";
const LABELS: &str = "say for each one";

/// As the application names a recording by itself.
fn unnamed() -> Bed {
    let b = bed();
    for (id, title) in [
        (&b.launch, "Wednesday meeting, 23 Dec, 9:51 AM"),
        (&b.rent, "Tuesday meeting, 22 Dec, 11:58 PM"),
    ] {
        b.store.rename_meeting(id, title).unwrap();
    }
    b
}

#[test]
fn the_word_null_is_never_a_title() {
    let mut b = unnamed();
    b.expect(TITLES, r#"{"1": "null", "2": "Null."}"#);
    // Each then gets a question of its own.
    b.expect(TITLE, r#"{"title": "Opening the Coimbatore branch"}"#);
    b.expect(TITLE, r#"{"title": "null"}"#);
    b.expect(TITLE, r#"{"title": "Tuesday meeting"}"#);
    let reply = b.ask("Give all my meetings better titles");
    let plan = Bed::plan(&reply);
    assert_eq!(plan.len(), 2);
    assert_eq!(plan[0].1, Some("Opening the Coimbatore branch"));
    // The words of the meeting itself, when the model finds nothing twice.
    let own = plan[1].1.unwrap();
    assert!(!own.to_lowercase().contains("null") && own.split(' ').count() > 2);
}

#[test]
fn a_meeting_without_words_keeps_its_name() {
    let mut b = bed();
    let empty = library::Talk {
        title: "Wednesday meeting, 23 Dec, 9:51 AM",
        said: "",
        summary: None,
        ..library::rent()
    };
    library::add(&b.store, &empty);
    b.expect(TITLES, r#"{"1": "Untitled", "2": "none", "3": "null"}"#);
    let reply = b.ask("Give all my meetings better titles");
    assert!(reply.changes.is_empty());
    assert!(
        reply.text.contains("no words in 1 meeting,"),
        "{}",
        reply.text
    );
}

#[test]
fn once_again_does_the_last_request_again() {
    let mut b = bed();
    for text in [
        "Make a folder for each project",
        "once again do it",
        "try again",
        "மீண்டும் செய்",
    ] {
        b.expect(LABELS, r#"{"1": "Coimbatore", "2": "Salem"}"#);
        let reply = b.ask(text);
        assert_eq!(Bed::plan(&reply).len(), 2, "{text}");
    }
    let reply = b.ask("yes do it");
    assert!(reply.changes.is_empty() && reply.text.contains("button"));
}

#[test]
fn folders_get_no_empty_or_copied_names() {
    let mut b = bed();
    b.expect(LABELS, r#"{"1": "null", "2": "Orion"}"#);
    let reply = b.ask("Make a folder for each project");
    assert!(reply.changes.is_empty(), "{}", reply.text);
    b.earlier.clear();
    b.expect(LABELS, r#"{"1": "Miscellaneous", "2": "Salem"}"#);
    let reply = b.ask("Make a folder for each project");
    assert_eq!(
        Bed::plan(&reply),
        [("Salem rent", None, Some("Salem"))],
        "only the one that says something"
    );
}

#[test]
fn a_time_without_meetings_is_not_all_meetings() {
    let mut b = bed();
    for text in [
        "What was said about the rent 40 days ago?",
        "Sort the meetings from 40 days ago into folders",
    ] {
        b.earlier.clear();
        let reply = b.ask(text);
        assert!(reply.text.contains("no meetings from that time"), "{text}");
        assert!(reply.changes.is_empty());
    }
}

#[test]
fn a_question_about_today_still_reads_an_older_meeting() {
    let mut b = bed();
    // Nothing in the bed is from 40 days ago, so the time cannot be meant.
    let ids = vec![b.rent.clone()];
    let scope = AssistantScope::Meetings { ids };
    b.expect(ANSWER, "Nothing is due [1].");
    let reply = b
        .request("What was agreed 40 days ago about the rent?", scope, None)
        .unwrap();
    assert!(!reply.text.contains("no meetings from that time"));
    b.earlier.clear();
    b.expect(ANSWER, "Nothing is due [1].");
    let reply = b.ask("What was due 40 days ago?");
    assert!(!reply.text.contains("no meetings from that time"));
}

#[test]
fn a_time_reaches_every_meeting_in_it() {
    let mut b = bed();
    b.expect(ANSWER, "The rent was discussed [1].");
    b.ask("last 3 days before what mention about rent");
    let (_, material) = b.model.asked.last().unwrap();
    assert!(material.contains("## Salem rent"));
    assert!(material.contains("## Coimbatore branch launch"));
}

#[test]
fn own_notes_are_fetched_word_for_word_without_a_model() {
    let mut b = bed();
    library::notes(&b.store, &b.rent, &["Ask Priya about the deposit", "Lunch"]);
    let quick = b.store.new_quick_note().unwrap();
    let line = "Deposit receipt is in the blue file";
    let doc = serde_json::json!({"type": "doc", "content": [
        {"type": "paragraph", "content": [{"type": "text", "text": line}]}
    ]});
    b.store.save_quick_note(&quick, &doc, 0, false).unwrap();

    let reply = b.ask("Get my notes about the deposit from the last 3 days");
    assert!(reply.text.contains("Ask Priya about the deposit"));
    assert!(reply.text.contains(line) && !reply.text.contains("Lunch"));
    assert_eq!(reply.sources.len(), 1);
    assert_eq!(reply.sources[0].meeting_id, b.rent);
    assert!(b.read.contains(&b.rent), "the answer goes with the meeting");

    let reply = b.ask("fetch all my notes");
    assert!(reply.text.contains("Lunch") && reply.text.contains(line));
    let reply = b.ask("show my notes about elephants");
    assert!(reply.text.contains("“elephants”"), "{}", reply.text);
    let reply = b.ask("get my notes from 40 days ago");
    assert!(reply.text.contains("no notes"));
}

#[test]
fn fetched_notes_go_only_with_the_meetings_they_show() {
    let mut b = bed();
    let quick = |text: &str, meeting: &str| {
        let id = b.store.new_quick_note().unwrap();
        let doc = serde_json::json!({"type": "doc", "content": [
            {"type": "paragraph", "content": [{"type": "text", "text": text}]}
        ]});
        b.store.save_quick_note(&id, &doc, 0, false).unwrap();
        b.store.attach_quick_note(&id, Some(meeting)).unwrap();
    };
    quick("Deposit receipt is in the blue file", &b.rent);
    quick("Order the balloons", &b.launch);
    let reply = b.ask("Get my notes about the deposit");
    assert!(reply.text.contains("blue file") && !reply.text.contains("balloons"));
    let read: Vec<_> = b.read.iter().cloned().collect();
    assert_eq!(read, [b.rent.clone()]);
}

#[test]
fn every_meeting_gets_a_title_without_a_model_reading_the_request() {
    let mut b = unnamed();
    // A title that shares its only word with the request is not what is meant.
    b.store.rename_meeting(&b.rent, "Clear").unwrap();
    b.expect(
        TITLES,
        r#"{"1": "Opening the Coimbatore branch", "2": "Rent for the Salem branch"}"#,
    );
    let reply = b.ask("Give every meeting a clear title");
    let titles: Vec<_> = Bed::plan(&reply).iter().map(|p| p.1).collect();
    assert_eq!(
        titles,
        [
            Some("Opening the Coimbatore branch"),
            Some("Rent for the Salem branch")
        ]
    );
}

#[test]
fn a_folder_nobody_named_does_not_spoil_titles() {
    let mut b = unnamed();
    let odd = r#"{"do": "titles", "folder": "Everything", "name": null}"#;
    b.expect(UNDERSTAND, odd);
    // An online model leaves out the one it has nothing for.
    b.expect(TITLES, r#"{"1": "Opening the Coimbatore branch"}"#);
    b.expect(TITLE, r#"{"title": "Rent for the Salem branch"}"#);
    let reply = b.ask("Give my meetings better titles");
    assert_eq!(Bed::plan(&reply).len(), 2);
}

#[test]
fn the_words_decide_when_the_model_cannot_say() {
    let mut b = unnamed();
    b.expect(UNDERSTAND, "Sure, I can help with that.");
    b.expect(UNDERSTAND, "{}");
    b.expect(
        TITLES,
        r#"{"1": "Opening the Coimbatore branch", "2": "Rent for the Salem branch"}"#,
    );
    let reply = b.ask("Give my meetings better titles");
    assert_eq!(Bed::plan(&reply).len(), 2);
}

#[test]
fn good_titles_are_said_to_be_good() {
    let mut b = bed();
    b.expect(TITLES, r#"{"1": null, "2": null}"#);
    let reply = b.ask("Give every meeting a clear title");
    assert!(reply.changes.is_empty());
    assert!(reply.text.contains("already say"), "{}", reply.text);
}

#[test]
fn a_question_about_deleting_deletes_nothing() {
    let asked = |text: &str| {
        let mut b = bed();
        b.expect(ANSWER, "I do not know.");
        let reply = b.ask(text);
        assert!(reply.changes.is_empty(), "{text}");
    };
    asked("Somebody said to drop the Salem meeting, who?");
    asked("Anyone say we should delete the Salem recording?");

    for wish in [
        "Delete the Salem meeting",
        "Can you delete the Salem meeting?",
        "The Salem meeting, could you delete it?",
    ] {
        let reply = bed().ask(wish);
        let deletes = matches!(&reply.changes[..], [ProposedChange::DeleteMeeting { .. }]);
        assert!(deletes, "{wish}");
    }
}

#[test]
fn asking_for_a_title_or_a_folder_changes_nothing() {
    for text in [
        "Give me the title of this meeting",
        "Remind me what the title of the rent meeting was",
        "Show me the titles of the meetings from last week",
        "I need to know in which folder the rent meeting is",
        "The transcript mentions a fix, what was it?",
    ] {
        let mut b = bed();
        b.expect(ANSWER, "I do not know.");
        let reply = b.beside(b.view(MeetingPart::Transcript), text);
        assert!(reply.changes.is_empty(), "{text}");
        assert_eq!(reply.text, "I do not know.", "{text}");
    }

    // A wish for a title still gets one.
    let mut b = bed();
    b.expect(
        UNDERSTAND,
        r#"{"do": "titles", "folder": null, "name": null}"#,
    );
    b.expect(TITLE, r#"{"title": "Rent for the Salem branch"}"#);
    let reply = b.beside(
        b.view(MeetingPart::Summary),
        "Give this meeting a better title",
    );
    assert_eq!(Bed::plan(&reply).len(), 1);
}
