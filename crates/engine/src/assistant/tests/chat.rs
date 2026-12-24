use super::*;
use MeetingPart::*;

#[test]
fn an_answer_names_its_sources_from_the_transcript() {
    let mut b = bed();
    // The model reads the summary first, so the passages have later numbers.
    b.expect(
        ANSWER,
        "The generator arrives on 14 January [7]. We open on the 20th [1][99].",
    );
    let reply = b.beside(b.view(Summary), "When does the generator arrive?");
    assert!(
        reply.text.contains("[1]") && reply.text.contains("[2]"),
        "{}",
        reply.text
    );
    assert!(!reply.text.contains("99") && !reply.text.contains("[7]"));
    assert_eq!(reply.sources.len(), 2);
    assert_eq!(reply.sources[0].number, 1);
    assert_eq!(reply.sources[1].number, 2);
    let (_, material) = &b.model.asked[0];
    for source in &reply.sources {
        assert_eq!(source.meeting_id, b.launch);
        assert_eq!(source.meeting_title, "Coimbatore branch launch");
    }
    assert!(material.contains("Arun: The interiors are finished."));
    assert!(b.seen.len() >= 2 && !b.seen[0].contains("99"));
}

#[test]
fn time_and_speaker_come_from_the_transcript() {
    let mut b = bed();
    b.expect(ANSWER, "One.");
    b.beside(b.view(Summary), "Who calls the landlord?");
    let material = b.model.asked[0].1.clone();
    let line = material
        .lines()
        .find(|l| l.contains("I will call the landlord"))
        .unwrap();
    let number = line
        .split(']')
        .next()
        .unwrap()
        .trim_start_matches('[')
        .to_owned();
    b.earlier.clear();
    b.expect(
        ANSWER,
        &format!("Arun does, he said so at 99:99 [{number}]."),
    );
    let reply = b.beside(b.view(Summary), "Who calls the landlord?");
    let source = &reply.sources[0];
    assert_eq!(source.speaker.as_deref(), Some("Arun"));
    assert_eq!(source.start_ms, Some(15_000));
    assert_eq!(source.part, Transcript);
    let transcript = b.store.transcript(&b.launch).unwrap();
    assert!(transcript
        .segments
        .iter()
        .any(|s| Some(&s.id) == source.segment_id.as_ref()));
}

#[test]
fn a_foreign_question_is_also_searched_in_english() {
    let mut b = bed();
    b.expect(WORDS, r#"{"words": ["advertising", "budget"]}"#);
    b.expect(ANSWER, "2,50,000 ரூபாய். இன்னும் ஒப்புதல் இல்லை.");
    let reply = b.ask("விளம்பர பட்ஜெட் எவ்வளவு? என்ன நிலை?");
    assert!(reply.text.contains("2,50,000"));
    let (instructions, material) = &b.model.asked[1];
    assert!(material.contains("The advertising budget is 2,50,000 rupees"));
    assert!(instructions.contains("Answer in Tamil"));
}

#[test]
fn follow_ups_change_the_answer_before_and_keep_its_sources() {
    let mut b = bed();
    b.expect(
        ANSWER,
        "The branch opens on the 20th of January, and the ATM is open [1].",
    );
    let first = b.beside(b.view(Summary), "When do we open?");
    b.expect(REWORK, "Opens 20 January [1].");
    let shorter = b.beside(b.view(Summary), "make it shorter");
    assert_eq!(shorter.text, "Opens 20 January [1].");
    assert_eq!(shorter.sources, first.sources);
    b.expect("You are a translator", "ஜனவரி 20 அன்று திறப்பு.");
    let tamil = b.beside(b.view(Summary), "and in Tamil");
    assert!(
        tamil.text.starts_with("ஜனவரி 20 அன்று திறப்பு. [1]"),
        "{}",
        tamil.text
    );
    assert_eq!(tamil.sources, first.sources);
    b.expect("You are a translator", "20 जनवरी को खुलेगा।");
    let hindi = b.beside(b.view(Summary), "and in Hindi");
    assert!(hindi.text.starts_with("20 जनवरी"));
    let material = &b.model.asked[0].1;
    assert!(
        material.contains("Opens 20 January"),
        "not from the Tamil one"
    );
}

#[test]
fn a_long_chat_is_told_only_in_part() {
    let mut b = bed();
    for n in 0..30 {
        let question = format!("Question {n} {}", "x".repeat(5000));
        b.earlier.push(message(MessageRole::Person, &question));
        let answer = format!("Answer {n} {}", "y".repeat(20_000));
        b.earlier.push(message(MessageRole::Assistant, &answer));
    }
    b.expect(ANSWER, "Arun does.");
    b.beside(b.view(Summary), "Who calls the landlord?");
    let material = &b.model.asked[0].1;
    assert!(material.contains("Question 29") && material.contains("Answer 26"));
    assert!(!material.contains("Question 25"));
    assert!(material.len() < 20_000);
}

#[test]
fn a_draft_has_no_source_numbers() {
    let mut b = bed();
    b.expect(DRAFT, "Dear all,\nwe open on 20 January [2].\nPriya");
    let reply = b.beside(b.view(Summary), "Draft a follow-up email");
    assert_eq!(reply.text, "Dear all,\nwe open on 20 January.\nPriya");
    assert!(reply.sources.is_empty() && reply.changes.is_empty());
}

#[test]
fn comparing_reads_only_the_meetings_named() {
    let mut b = bed();
    for talk in library::others() {
        library::add(&b.store, &talk);
    }
    b.expect(ANSWER, "Both are about branches.");
    b.ask("Compare the Coimbatore launch with the Salem rent");
    let material = &b.model.asked[0].1;
    assert!(material.contains("## Coimbatore branch launch"));
    assert!(material.contains("## Salem rent"));
    assert!(!material.contains("Zenith"));
}

#[test]
fn a_question_about_a_selection_is_about_it() {
    let mut b = bed();
    b.expect(ANSWER, "It means no second sign.");
    let focus = b.selected(Summary, "The second billboard was rejected", &[]);
    b.beside(focus, "Explain this");
    let material = &b.model.asked[0].1;
    assert!(material.contains("<selected>\nThe second billboard was rejected\n</selected>"));
}

#[test]
fn a_tiny_context_still_gives_an_answer() {
    let mut b = bed();
    b.model.context = 2048;
    let said = "Arun: We talked about nothing that matters for a long while.\n".repeat(400);
    let said = format!("{said}Priya: The landlord wants a deposit of 5 lakh.\n");
    let talk = library::Talk {
        title: "Long talk",
        language: "en",
        said: Box::leak(said.into_boxed_str()),
        summary: None,
    };
    let id = library::add(&b.store, &talk);
    b.expect(ANSWER, "A deposit of 5 lakh.");
    let scope = AssistantScope::Meetings { ids: vec![id] };
    b.request("What deposit does the landlord want?", scope, None)
        .unwrap();
    let material = &b.model.asked[0].1;
    assert!(material.contains("deposit of 5 lakh"));
    assert!(material.contains("only the parts that fit"));
}

#[test]
fn an_endless_answer_keeps_what_is_complete() {
    let mut b = bed();
    b.expect(
        ANSWER,
        "error unfinished It opens on 20 January. The ATM is still open. And th",
    );
    let reply = b.beside(b.view(Summary), "When do we open?");
    assert!(
        reply.text.contains("The ATM is still open."),
        "{}",
        reply.text
    );
    assert!(!reply.text.contains("And th"));
}

#[test]
fn trouble_and_cancelling_are_errors() {
    let mut b = bed();
    b.expect(ANSWER, "error cancelled");
    let error = b
        .request("What is new?", AssistantScope::All, None)
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::Cancelled);
}

#[test]
fn without_meetings_nothing_is_asked() {
    let dir = tempfile::tempdir().unwrap();
    let mut b = bed();
    b.store = Store::open(&dir.path().join("d"), Arc::new(MemorySecretStore::new())).unwrap();
    let reply = b.ask("What did we decide?");
    assert!(!reply.text.is_empty() && reply.changes.is_empty());
}

#[test]
fn every_meeting_that_was_read_is_told_even_when_none_is_named() {
    let mut b = bed();
    b.expect(ANSWER, "Nothing about that was found.");
    let reply = b.ask("What about the trip to Goa?");
    assert!(reply.sources.is_empty());
    assert!(b.read.contains(&b.launch) && b.read.contains(&b.rent));

    b.earlier.clear();
    b.expect(ANSWER, "No.");
    b.beside(b.view(Summary), "Who goes to Goa?");
    assert_eq!(b.read.iter().collect::<Vec<_>>(), [&b.launch]);

    b.earlier.clear();
    b.ask("Speaker 3 is Meena");
    assert!(b.read.is_empty(), "nothing was read to ask which meeting");
}
