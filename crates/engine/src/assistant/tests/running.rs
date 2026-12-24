//! While a meeting is being recorded.

use super::*;
use md_store::NewMeeting;
use LiveSpeaker::*;
use MeetingPart::*;

const TRANSLATOR: &str = "You are a translator";
const WRITE: &str = "You write something for a person's own notes";

fn line(id: u32, minute: i64, speaker: LiveSpeaker, text: &str) -> LiveLine {
    LiveLine {
        id,
        start_ms: minute * 60_000,
        text: text.into(),
        settled: true,
        speaker: Some(speaker),
    }
}

/// A meeting that is being recorded, looked at by the person.
fn recording(lines: Vec<LiveLine>) -> (Bed, AssistantFocus) {
    let mut b = bed();
    let new = NewMeeting {
        title: "Vendor call".into(),
        origin: MeetingOrigin::Recorded,
        source_name: None,
        language: None,
        expected_speakers: None,
    };
    let made = b
        .store
        .create_meeting(new, RecoveryPolicy::Recoverable, &[]);
    let meeting_id = made.unwrap().0.id;
    b.live = Some(LiveWords {
        running: true,
        words: LiveTranscript {
            meeting_id: meeting_id.clone(),
            state: LiveState::On,
            message: None,
            lines,
        },
    });
    let focus = AssistantFocus {
        meeting_id,
        ..b.view(Transcript)
    };
    (b, focus)
}

fn talk() -> Vec<LiveLine> {
    vec![
        line(1, 0, You, "The first delivery is on Monday."),
        line(2, 30, Others, "We need the advance by Friday."),
        line(3, 32, Voice { number: 2 }, "I send the invoice tonight."),
    ]
}

#[test]
fn what_was_missed_is_in_the_last_minutes() {
    let (mut b, focus) = recording(talk());
    b.expect(ANSWER, "- They need the advance by Friday [1].");
    let reply = b.beside(focus, "What did I miss?");
    let (_, material) = &b.model.asked[0];
    assert!(material.contains("[1] Others: We need the advance by Friday."));
    assert!(material.contains("[2] Speaker 2: I send the invoice tonight."));
    assert!(!material.contains("first delivery"), "{material}");
    assert!(b.model.asked[0].0.contains("only a guess"));
    let source = &reply.sources[0];
    assert_eq!(source.part, Transcript);
    assert_eq!(
        (source.segment_id.as_ref(), source.start_ms),
        (None, Some(30 * 60_000))
    );
    assert_eq!(source.speaker.as_deref(), Some("Others"));

    b.expect(ANSWER, "All.");
    b.ask("What was said in the last 40 minutes?");
    assert!(b.model.asked[0].1.contains("first delivery"));
    b.expect(ANSWER, "எல்லாம்.");
    b.ask("கடைசி 3 நிமிடங்களில் என்ன பேசினார்கள்?");
    assert!(!b.model.asked[0].1.contains("first delivery"));
}

#[test]
fn all_of_it_so_far_and_other_meetings_can_be_asked_about() {
    let (mut b, focus) = recording(talk());
    for request in [
        "Summarise the discussion so far",
        "What are the pending action items?",
        "Summarise this meeting",
        "Write a summary",
    ] {
        b.earlier.clear();
        b.expect(ANSWER, "The first delivery is on Monday [1].");
        let reply = b.beside(focus.clone(), request);
        assert!(b.model.asked[0].1.contains("invoice tonight"), "{request}");
        assert!(reply.changes.is_empty() && reply.sources.len() == 1);
    }
    b.earlier.clear();
    b.expect(ANSWER, "Arun does.");
    b.beside(b.view(Summary), "Who calls the landlord?");
    assert!(!b.model.asked[0].1.contains("invoice"));
}

#[test]
fn the_last_part_is_translated_passage_by_passage() {
    let (mut b, focus) = recording(talk());
    b.expect(TRANSLATOR, "வெள்ளிக்கிழமைக்குள் முன்பணம் வேண்டும்.");
    b.expect(TRANSLATOR, "இன்றிரவு பில் அனுப்புகிறேன்.");
    let reply = b.beside(focus, "Translate the last discussion into Tamil");
    let text = &reply.text;
    assert!(text.starts_with("- **Others:** வெள்ளி"), "{text}");
    assert!(text.contains("- **Speaker 2:** இன்றிரவு பில் அனுப்புகிறேன். [2]"));
    assert_eq!(reply.sources.len(), 2);
}

#[test]
fn notes_can_be_written_meanwhile() {
    let (mut b, focus) = recording(talk());
    let markdown = |reply: &Reply| match &reply.changes[0] {
        ProposedChange::Notes { markdown, .. } => markdown.clone(),
        other => panic!("{other:?}"),
    };
    let selected = AssistantFocus {
        selection: Some(AssistantSelection {
            text: "We need the advance by Friday.".into(),
            segment_ids: vec![],
        }),
        ..focus.clone()
    };
    let reply = b.beside(selected, "Add this to my thoughts");
    assert_eq!(markdown(&reply), "We need the advance by Friday.");

    b.earlier.clear();
    b.expect(WRITE, "- Advance by Friday");
    let reply = b.beside(focus.clone(), "Add what was just said to my notes");
    assert!(!b.model.asked[0].1.contains("first delivery"));
    assert_eq!(markdown(&reply), "- Advance by Friday");

    b.earlier.clear();
    b.expect(ANSWER, "The advance is due on Friday [1].");
    b.beside(focus.clone(), "What did I miss?");
    let reply = b.beside(focus, "Add this to my notes");
    assert_eq!(markdown(&reply), "The advance is due on Friday.");
}

#[test]
fn what_comes_after_the_recording_is_explained_and_nothing_is_proposed() {
    let (mut b, focus) = recording(talk());
    for request in [
        "Remove the point about lunch from the summary",
        "Speaker 2 is Meena",
        "Transcribe this meeting again",
        "Delete this meeting",
    ] {
        b.earlier.clear();
        let reply = b.beside(focus.clone(), request);
        assert!(reply.changes.is_empty(), "{request}");
        assert!(
            reply.text.contains("still being recorded"),
            "{}",
            reply.text
        );
    }
}

#[test]
fn without_words_it_says_so() {
    let (mut b, focus) = recording(vec![]);
    let reply = b.beside(focus.clone(), "What did I miss?");
    assert!(reply.text.contains("no words of this recording"));
    let reply = b.beside(focus, "Summarise the discussion so far");
    assert!(reply.text.contains("no words of this recording"));
}

#[test]
fn a_long_recording_gives_its_end_and_what_fits_the_question() {
    let mut lines = vec![line(0, 0, You, "The warehouse key is with Asha.")];
    for i in 1..600 {
        let who = if i % 2 == 0 { You } else { Others };
        let text = format!("Now we go on with item {i}, which needs a few more words.");
        lines.push(line(i, i64::from(i), who, &text));
    }
    let (mut b, focus) = recording(lines);
    b.model.context = 8000;
    b.expect(ANSWER, "Asha has it [1].");
    b.beside(focus, "Who has the warehouse key?");
    let material = &b.model.asked[0].1;
    assert!(material.contains("with Asha"));
    assert!(material.contains("item 599,"), "the end");
    assert!(material.contains("only the parts that fit"));
}

#[test]
fn a_large_model_is_brief_during_a_recording() {
    let words = |i: u32| format!("Now we go on with item {i}, which needs a few more words.");
    let lines = |n: u32| -> Vec<_> {
        let who = |i| if i % 2 == 0 { You } else { Others };
        (0..n).map(|i| line(i, 0, who(i), &words(i))).collect()
    };
    let read = |large: bool| {
        let (mut b, focus) = recording(lines(600));
        b.model.descriptor.memory_bytes = if large { 10_300_000_000 } else { 2_700_000_000 };
        b.expect(ANSWER, "Items [1].");
        b.beside(focus, "Summarise the discussion so far");
        b.model.asked[0].1.len()
    };
    let (small, large) = (read(false), read(true));
    assert!(large * 2 < small, "{large} of {small}");

    let (mut b, focus) = recording(lines(14));
    b.model.descriptor.memory_bytes = 10_300_000_000;
    for i in 4..14 {
        b.expect(TRANSLATOR, &format!("இப்போது {i} பற்றி பேசுகிறோம்."));
    }
    let reply = b.beside(focus, "Translate the last discussion into Tamil");
    assert_eq!(reply.sources.len(), 10);
    assert!(reply.text.contains("only the last 10"), "{}", reply.text);
}
