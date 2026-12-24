use super::*;
use MeetingPart::Summary;

fn proposed(reply: &Reply) -> (&SummaryContent, &SummaryContent) {
    match reply.changes.as_slice() {
        [ProposedChange::Summary { before, after, .. }] => (before, after),
        other => panic!("not a summary: {other:?}, {}", reply.text),
    }
}

const CORRECT: &str = "Correct the spelling";
const TRANSLATE: &str = "You are a translator";

#[test]
fn grammar_is_fixed_and_a_changed_number_is_refused() {
    let mut b = bed();
    for line in [
        "The team talked about the launch of the Coimbatore branch. The interiors are finished and the branch can open on 20 January.",
        "The generator arrives on 15 January.",
        "The advertising budget of 2,50,000 rupees is not approved yet.",
        "Lunch was biryani.",
        "The second billboard was rejected because it is too expensive.",
        "Confirm the opening date with the landlord by Friday.",
        "Send the invitations next week",
    ] {
        b.expect(CORRECT, line);
    }
    let reply = b.beside(b.view(Summary), "Fix grammar mistakes in the summary");
    let (before, after) = proposed(&reply);
    assert!(after.overview.contains("interiors are"));
    // The model made 15 of 14, so the old line stays.
    assert_eq!(after.key_points[0], before.key_points[0]);
    assert!(after.key_points[1].contains("is not approved"));
    // And no full stop where there was none.
    assert_eq!(after.actions, before.actions);
}

#[test]
fn a_translation_keeps_owners_and_dates_and_the_next_is_made_from_the_original() {
    let mut b = bed();
    for line in ["கிளை 20 ஜனவரி", "14 ஜனவரி", "2,50,000", "உணவு", "பலகை"]
    {
        b.expect(TRANSLATE, line);
    }
    // Friday got lost, twice.
    b.expect(TRANSLATE, "தேதி");
    b.expect(TRANSLATE, "தேதி");
    b.expect(TRANSLATE, "அழைப்பிதழ்");
    let reply = b.beside(b.view(Summary), "Translate the summary into Tamil");
    let (before, after) = proposed(&reply);
    assert_eq!(after.key_points[2], "உணவு");
    assert_eq!(after.actions[0], before.actions[0]);
    assert_eq!(after.actions[1].text, "அழைப்பிதழ்");
    assert!(b.model.asked[0].0.contains("into Tamil"));
    assert!(b.model.asked[5].0.contains("Friday = வெள்ளிக்கிழமை"));

    for line in [
        "शाखा 20 जनवरी",
        "14 जनवरी",
        "2,50,000",
        "खाना",
        "बोर्ड",
        "शुक्रवार",
        "निमंत्रण",
    ] {
        b.expect(TRANSLATE, line);
    }
    let reply = b.beside(b.view(Summary), "now in Hindi");
    let (before, after) = proposed(&reply);
    assert_eq!(after.decisions, ["बोर्ड"]);
    assert!(before.overview.starts_with("The team"));
    assert!(b.model.asked[0].1.contains("The team talked"));
}

#[test]
fn single_points_are_removed_added_and_owned() {
    let mut b = bed();
    b.expect(EDIT, r#"{"edits": [{"do": "remove", "line": "K3"}]}"#);
    let reply = b.beside(b.view(Summary), "Remove the point about lunch");
    let (before, after) = proposed(&reply);
    assert_eq!(after.key_points, before.key_points[..2]);
    assert_eq!(after.decisions, before.decisions);

    b.earlier.clear();
    b.expect(
        EDIT,
        r#"{"edits": [{"do": "add", "to": "key points", "text": "The ATM needs two more weeks"}]}"#,
    );
    let reply = b.beside(
        b.view(Summary),
        "Add a key point that the ATM needs two more weeks",
    );
    assert_eq!(
        proposed(&reply).1.key_points[3],
        "The ATM needs two more weeks"
    );

    b.earlier.clear();
    b.expect(
        EDIT,
        r#"{"edits": [{"do": "owner", "line": "A2", "owner": "Meena"}]}"#,
    );
    let reply = b.beside(
        b.view(Summary),
        "Add her, Meena, to the second action point",
    );
    assert_eq!(
        proposed(&reply).1.actions[1].owner.as_deref(),
        Some("Meena")
    );
}

#[test]
fn an_owner_who_was_there_needs_no_model() {
    let mut b = bed();
    let request = "சுருக்கத்தில் இரண்டாவது செயலுக்கு Arun பொறுப்பு";
    let reply = b.beside(b.view(Summary), request);
    assert_eq!(proposed(&reply).1.actions[1].owner.as_deref(), Some("Arun"));
}

#[test]
fn invalid_edits_are_asked_for_once_more_and_then_given_up() {
    let mut b = bed();
    b.expect(EDIT, "no json");
    // A number and a person nobody spoke of.
    b.expect(
        EDIT,
        r#"{"edits": [{"do": "add", "to": "decisions", "text": "Pay 987 rupees"}]}"#,
    );
    let reply = b.beside(b.view(Summary), "Add the decision about paying");
    assert!(reply.changes.is_empty() && !reply.text.is_empty());

    b.earlier.clear();
    b.expect(
        EDIT,
        r#"{"edits": [{"do": "owner", "line": "A2", "owner": "Zoltan"}]}"#,
    );
    b.expect(EDIT, r#"{"edits": [{"do": "remove", "line": "O1"}]}"#);
    let reply = b.beside(b.view(Summary), "Add an owner to the second action");
    assert!(reply.changes.is_empty());
}

#[test]
fn only_the_selected_part_changes() {
    let mut b = bed();
    b.expect(REWRITE, r#"{"1": "declined"}"#);
    let focus = b.selected(Summary, "rejected", &[]);
    let reply = b.beside(focus, "Rewrite this politely");
    let (before, after) = proposed(&reply);
    assert_eq!(
        after.decisions,
        ["The second billboard was declined because it is too expensive."]
    );
    assert_eq!(
        (&after.overview, &after.key_points),
        (&before.overview, &before.key_points)
    );

    b.earlier.clear();
    let focus = b.selected(Summary, "Lunch was biryani.", &[]);
    let reply = b.beside(focus, "Remove this");
    assert_eq!(proposed(&reply).1.key_points.len(), 2);
}

#[test]
fn a_meeting_without_a_summary_is_offered_one() {
    let mut b = bed();
    let id = library::add(&b.store, &library::others()[0]);
    let focus = AssistantFocus {
        meeting_id: id.clone(),
        ..b.view(Summary)
    };
    let reply = b.beside(focus, "Fix grammar mistakes in the summary");
    assert!(
        matches!(&reply.changes[..], [ProposedChange::Summarise { meetings }] if meetings[0].meeting_id == id)
    );
}

#[test]
fn the_offered_changes_work_on_the_summary_and_a_part_of_it() {
    let mut b = bed();
    let old = b.store.summary(&b.launch).unwrap().summary.unwrap();
    b.expect("in a professional tone", "Everybody spoke about nothing");
    // Asked again, because the name of the place got lost.
    let better = "The team discussed the launch of the Coimbatore branch. The interiors are finished, and the branch can open on 20 January.";
    b.expect("Every name and number", better);
    // Those with three words are left alone.
    let points = [&old.key_points[..], &old.decisions[..]].concat();
    let points = points.iter().chain(old.actions.iter().map(|a| &a.text));
    for _ in points.filter(|p| p.split_whitespace().count() > 3) {
        b.expect("in a professional tone", "x");
        b.expect("Every name and number", "x");
    }
    let focus = b.view(Summary);
    let reply = b.beside(focus, "Rewrite the summary in a more professional tone");
    let (before, after) = proposed(&reply);
    assert_eq!(after.overview, better);
    assert_eq!(after.key_points, before.key_points);

    b.earlier.clear();
    let focus = b.selected(
        Summary,
        "The second billboard was rejected because it is too expensive.",
        &[],
    );
    b.expect("shorter", "The second billboard was rejected.");
    let reply = b.beside(focus, "Shorten this");
    assert_eq!(
        proposed(&reply).1.decisions,
        ["The second billboard was rejected."]
    );

    // Neither are the other lines said to have failed.
    b.earlier.clear();
    let focus = b.selected(Summary, "Lunch was biryani.", &[]);
    b.expect(TRANSLATE, "மதிய உணவு பிரியாணி.");
    let reply = b.beside(focus, "Translate this into Tamil");
    assert!(!reply.text.contains("could not"), "{}", reply.text);

    // A tone that changed nothing is asked for once more.
    b.earlier.clear();
    let line = "The second billboard was rejected because it is too expensive.";
    let focus = b.selected(Summary, line, &[]);
    b.expect("in a casual", line);
    b.expect(
        "in other words",
        "We said no to the second billboard, it costs too much.",
    );
    let reply = b.beside(focus, "Rewrite this in a more casual tone");
    assert!(proposed(&reply).1.decisions[0].starts_with("We said no"));
}

#[test]
fn a_summary_whose_overview_was_deleted_can_still_be_changed() {
    let mut b = bed();
    let mut talk = library::launch();
    talk.summary.as_mut().unwrap().overview.clear();
    b.launch = library::add(&b.store, &talk);
    let focus = b.selected(
        Summary,
        "The second billboard was rejected because it is too expensive.",
        &[],
    );
    b.expect("shorter", "The second billboard was rejected.");
    let reply = b.beside(focus, "Shorten this");
    let (before, after) = proposed(&reply);
    assert!(before.overview.is_empty() && after.overview.is_empty());
    assert_eq!(after.decisions, ["The second billboard was rejected."]);
}
