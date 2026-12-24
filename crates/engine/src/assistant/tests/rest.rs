//! Speakers, passages, whole meetings and places.

use super::*;
use MeetingPart::*;

const PEOPLE: &str = "You read who the speakers";

#[test]
fn speakers_are_named_and_merged() {
    let mut b = bed();
    b.expect(
        PEOPLE,
        r#"{"people": [{"do": "rename", "speaker": "Speaker 3", "name": "Meena"}]}"#,
    );
    let reply = b.beside(b.view(Transcript), "Speaker 3 is Meena");
    assert!(
        matches!(&reply.changes[..], [ProposedChange::Speaker { current_name, new_name, .. }]
        if current_name == "Speaker 3" && new_name == "Meena")
    );

    b.earlier.clear();
    // Naming one like another person means that they are the same.
    b.expect(
        PEOPLE,
        r#"{"people": [{"do": "rename", "speaker": "Speaker 3", "name": "Arun"}]}"#,
    );
    let reply = b.beside(b.view(Transcript), "Speaker 3 is Arun");
    assert!(
        matches!(&reply.changes[..], [ProposedChange::MergeSpeakers { into_name, .. }] if into_name == "Arun")
    );

    b.earlier.clear();
    b.expect(
        PEOPLE,
        r#"{"people": [{"do": "rename", "speaker": "Speaker 3", "name": "Zoltan"}]}"#,
    );
    b.expect(
        PEOPLE,
        r#"{"people": [{"do": "rename", "speaker": "Speaker 9", "name": "Meena"}]}"#,
    );
    let reply = b.beside(b.view(Transcript), "Speaker 3 is Meena");
    assert!(reply.changes.is_empty() && reply.text.contains("Priya"));
}

#[test]
fn selected_passages_are_corrected_but_not_told_differently() {
    let mut b = bed();
    let transcript = b.store.transcript(&b.launch).unwrap();
    let said = transcript
        .segments
        .iter()
        .find(|s| s.text.contains("karoor"))
        .unwrap();
    let ids = [said.id.clone()];
    let focus = b.selected(Transcript, &said.text, &ids);
    let reply = b.beside(focus.clone(), "Change karoor to Karur");
    assert!(
        matches!(&reply.changes[..], [ProposedChange::Passage { before, after, segment_id, .. }]
        if *before == said.text && after.contains("Karur team") && *segment_id == said.id)
    );

    b.earlier.clear();
    b.expect("Correct the spelling", "No.");
    let reply = b.beside(focus, "Fix the spelling");
    assert!(reply.changes.is_empty());

    b.earlier.clear();
    let reply = b.beside(b.view(Transcript), "Correct the transcript");
    assert!(reply.changes.is_empty(), "nothing is selected");
}

#[test]
fn whole_meetings_are_deleted_and_summarised_one_step_later() {
    let mut b = bed();
    let reply = b.beside(b.view(Summary), "Delete this meeting");
    assert!(
        matches!(&reply.changes[..], [ProposedChange::DeleteMeeting { meeting }] if meeting.meeting_id == b.launch)
    );
    assert_eq!(b.store.meetings_in(&AssistantScope::All).unwrap().len(), 2);

    b.earlier.clear();
    let new = library::add(&b.store, &library::others()[3]);
    let reply = b.ask("Summarise all meetings");
    assert!(
        matches!(&reply.changes[..], [ProposedChange::Summarise { meetings }] if meetings.len() == 1 && meetings[0].meeting_id == new)
    );

    b.earlier.clear();
    let reply = b.beside(b.view(Summary), "Transcribe this meeting again");
    assert!(
        matches!(&reply.changes[..], [ProposedChange::TranscribeAgain { meeting }] if meeting.meeting_id == b.launch)
    );
    b.store.dispose_audio(&b.launch).unwrap();
    let reply = b.beside(b.view(Summary), "Transcribe this meeting again");
    assert!(reply.changes.is_empty() && !reply.text.is_empty());
}

fn place(reply: &Reply) -> &AppPlace {
    match &reply.changes[..] {
        [ProposedChange::Open { place }] => place,
        other => panic!("not a place: {other:?}, {}", reply.text),
    }
}

#[test]
fn places_are_found() {
    let mut b = bed();
    b.store.create_folder("Finance").unwrap();
    assert_eq!(place(&b.ask("Open the settings")), &AppPlace::Settings);
    assert_eq!(place(&b.ask("Go to AI models")), &AppPlace::Models);
    assert_eq!(place(&b.ask("Start a recording")), &AppPlace::Recording);
    assert!(
        matches!(place(&b.ask("Open the folder Finance")), AppPlace::Folder { name, .. } if name == "Finance")
    );
    let reply = b.ask("Open the summary of the Salem rent meeting");
    assert!(
        matches!(place(&reply), AppPlace::Meeting { meeting, part: Some(Summary), .. } if meeting.meeting_id == b.rent)
    );
    let reply = b.ask("Take me to where they talked about the generator");
    let AppPlace::Meeting {
        segment_id: Some(id),
        ..
    } = place(&reply)
    else {
        panic!("no passage");
    };
    let transcript = b.store.transcript(&b.launch).unwrap();
    assert!(transcript
        .segments
        .iter()
        .any(|s| s.id == *id && s.text.contains("generator")));
}

#[test]
fn an_unclear_request_is_sorted_by_the_model_and_else_is_a_question() {
    let mut b = bed();
    b.expect(SORT_REQUEST, "not json");
    b.expect(SORT_REQUEST, r#"{"kind": "cooking"}"#);
    b.expect(ANSWER, "Nothing on that.");
    let reply = b.ask("Landlord, Thursday");
    assert_eq!(reply.text, "Nothing on that.");
}
