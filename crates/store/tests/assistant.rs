//! Conversations with the Assistant and the changes it proposes.

mod common;

use common::*;
use md_store::*;
use md_types::*;

fn ask(text: &str, meeting: Option<&str>) -> AssistantAsk {
    AssistantAsk {
        conversation_id: None,
        text: text.into(),
        scope: AssistantScope::All,
        focus: meeting.map(|id| AssistantFocus {
            meeting_id: id.into(),
            part: MeetingPart::Transcript,
            selection: Some(AssistantSelection {
                text: "selected words".into(),
                segment_ids: vec![],
            }),
            notes_block: None,
        }),
    }
}

fn answer(text: &str, changes: Vec<ProposedChange>) -> FinishedAnswer {
    FinishedAnswer {
        text: text.into(),
        state: MessageState::Done,
        sources: vec![],
        changes,
        model: Some(used("writer")),
        read: vec![],
    }
}

/// An answer with these changes: its id and theirs.
fn propose(f: &Fixture, changes: Vec<ProposedChange>) -> (String, Vec<String>) {
    let (conversation, id) = f.store.ask_question(&ask("Do it", None)).unwrap();
    assert!(f.store.finish_answer(&id, answer("Here", changes)).unwrap());
    let messages = f
        .store
        .conversation(&conversation.info.id)
        .unwrap()
        .messages;
    let ids = messages[1].changes.iter().map(|c| c.id.clone()).collect();
    (id, ids)
}

fn transcribed(f: &Fixture) -> String {
    let (m, _) = f.meeting(1);
    let segments = [
        segment(0, Some(0), "The budget is tight"),
        segment(1000, Some(1), "This is agreed"),
    ];
    f.store
        .replace_transcript(&m.id, &speakers(2), &segments, &UsedModels::default())
        .unwrap();
    m.id
}

fn source(meeting: &str) -> AssistantSource {
    AssistantSource {
        number: 1,
        meeting_id: meeting.into(),
        meeting_title: "Quarterly review".into(),
        part: MeetingPart::Summary,
        segment_id: None,
        start_ms: None,
        speaker: None,
        excerpt: "secret".into(),
    }
}

fn passage(f: &Fixture, meeting: &str, index: usize, after: &str) -> ProposedChange {
    let segment = f.store.transcript(meeting).unwrap().segments[index].clone();
    ProposedChange::Passage {
        meeting_id: meeting.into(),
        meeting_title: String::new(),
        segment_id: segment.id,
        start_ms: segment.start_ms,
        before: segment.text,
        after: after.into(),
    }
}

fn words(f: &Fixture, meeting: &str) -> Vec<String> {
    let transcript = f.store.transcript(meeting).unwrap();
    transcript.segments.into_iter().map(|s| s.text).collect()
}

fn refused<T>(result: Result<T>) {
    assert_eq!(code(result), ErrorCode::InvalidState);
}

#[test]
fn a_question_is_answered_and_kept() {
    let f = Fixture::new();
    let m = transcribed(&f);
    let (c, id) = f
        .store
        .ask_question(&ask(" What was agreed?\nTell me ", Some(&m)))
        .unwrap();
    assert_eq!(c.info.title, "What was agreed?");
    assert_eq!(c.messages.len(), 2);
    assert_eq!(
        c.messages[0].selection.as_ref().unwrap().text,
        "selected words"
    );
    assert_eq!(c.messages[1].state, MessageState::Waiting);

    let mut next = ask("And then?", None);
    next.conversation_id = Some(c.info.id.clone());
    refused(f.store.ask_question(&next));
    assert!(f
        .store
        .set_answer_state(&id, &MessageState::Writing)
        .unwrap());
    assert!(f.store.finish_answer(&id, answer("Yes", vec![])).unwrap());
    // Nobody waits for it any more.
    assert!(!f
        .store
        .set_answer_state(&id, &MessageState::Reading)
        .unwrap());
    assert!(!f.store.finish_answer(&id, answer("No", vec![])).unwrap());
    // A person may want another answer, but not while one is being written.
    let again = f.store.reset_answer(&id).unwrap();
    assert_eq!(again.messages[1].state, MessageState::Waiting);
    assert!(again.messages[1].text.is_empty());
    refused(f.store.reset_answer(&id));
    assert!(f.store.finish_answer(&id, answer("Yes", vec![])).unwrap());

    let (_, second) = f.store.ask_question(&next).unwrap();
    assert_eq!(f.store.question_of(&second).unwrap(), next);
    let f = f.reopen();
    let c = f.store.conversation(&c.info.id).unwrap();
    assert_eq!(c.messages[1].text, "Yes");
    assert_eq!(c.messages[3].state, MessageState::Stopped);
    let again = f.store.reset_answer(&second).unwrap();
    assert_eq!(again.messages[3].state, MessageState::Waiting);

    f.store.rename_conversation(&c.info.id, " Budget ").unwrap();
    assert_eq!(f.store.conversations().unwrap()[0].title, "Budget");
    f.store.delete_conversation(&c.info.id).unwrap();
    assert_eq!(f.count("SELECT count(*) FROM messages"), 0);
    assert_eq!(code(f.store.question_of(&second)), ErrorCode::NotFound);
    assert!(f.store.ask_question(&ask("  ", None)).is_err());
}

#[test]
fn deleting_a_meeting_clears_what_was_said_about_it() {
    let f = Fixture::new();
    let (gone, kept) = (transcribed(&f), transcribed(&f));
    let finish = |ask: &AssistantAsk, sources, changes| {
        let (c, id) = f.store.ask_question(ask).unwrap();
        let answer = FinishedAnswer {
            sources,
            ..answer("secret", changes)
        };
        assert!(f.store.finish_answer(&id, answer).unwrap());
        c.info.id
    };
    let by_source = finish(&ask("a", None), vec![source(&gone)], vec![]);
    let by_change = finish(&ask("b", None), vec![], vec![passage(&f, &gone, 0, "x")]);
    let by_focus = finish(&ask("c", Some(&gone)), vec![], vec![]);
    let other = finish(&ask("d", Some(&kept)), vec![source(&kept)], vec![]);
    let (unfinished, waiting) = f.store.ask_question(&ask("e", Some(&gone))).unwrap();
    // Reads all meetings, so only its sources will tell.
    let (_, late) = f.store.ask_question(&ask("f", None)).unwrap();

    f.store.delete_meeting(&gone).unwrap();
    for id in [by_source, by_change, by_focus] {
        let c = f.store.conversation(&id).unwrap();
        assert!(c.messages[0].selection.is_none());
        let answer = &c.messages[1];
        assert_eq!(answer.text, "");
        assert!(answer.sources.is_empty() && answer.changes.is_empty());
    }
    let c = f.store.conversation(&other).unwrap();
    assert_eq!(
        (c.messages[1].text.as_str(), c.messages[1].sources.len()),
        ("secret", 1)
    );
    assert!(c.messages[0].selection.is_some());

    assert!(!f
        .store
        .finish_answer(&waiting, answer("secret", vec![]))
        .unwrap());
    let c = f.store.conversation(&unfinished.info.id).unwrap();
    assert_eq!(c.messages[1].state, MessageState::Stopped);
    let named = FinishedAnswer {
        sources: vec![source(&gone)],
        ..answer("secret", vec![])
    };
    assert!(f.store.finish_answer(&late, named).unwrap());
    let left = "SELECT count(*) FROM messages WHERE text = 'secret'";
    assert_eq!(f.count(left), 1);
    let holds = format!(
        "SELECT (SELECT count(*) FROM messages WHERE instr(sources || about || coalesce(focus, ''), '{gone}'))
              + (SELECT count(*) FROM message_changes WHERE instr(what || coalesce(undo, ''), '{gone}'))"
    );
    assert_eq!(f.count(&holds), 0);
}

#[test]
fn an_answer_that_names_no_meeting_goes_with_those_it_was_made_from() {
    let f = Fixture::new();
    let (gone, kept) = (transcribed(&f), transcribed(&f));
    let read = |ids: &[&String], text: &str| FinishedAnswer {
        read: ids.iter().map(|id| (*id).clone()).collect(),
        ..answer(text, vec![])
    };
    let finish = |ask: &AssistantAsk, answer| {
        let (c, id) = f.store.ask_question(ask).unwrap();
        assert!(f.store.finish_answer(&id, answer).unwrap());
        c.info.id
    };
    let both = finish(&ask("a", None), read(&[&gone, &kept], "secret"));
    // "Shorter": made from the answer before, and so from the same meetings.
    let next = AssistantAsk {
        conversation_id: Some(both.clone()),
        ..ask("shorter", None)
    };
    finish(&next, read(&[], "secret in short"));
    let other = finish(&ask("b", None), read(&[&kept], "kept"));
    let (_, late) = f.store.ask_question(&ask("c", None)).unwrap();

    f.store.delete_meeting(&gone).unwrap();
    let texts = |id: &str| -> Vec<String> {
        let messages = f.store.conversation(id).unwrap().messages;
        let answers = messages.into_iter().skip(1).step_by(2);
        answers.map(|m| m.text).collect()
    };
    assert_eq!(texts(&both), ["", ""]);
    assert_eq!(texts(&other), ["kept"]);
    // Still being written when the meeting was deleted.
    f.store
        .finish_answer(&late, read(&[&gone], "secret"))
        .unwrap();
    let left = "SELECT count(*) FROM messages WHERE instr(text, 'secret')";
    assert_eq!(f.count(left), 0);
}

#[test]
fn passages_are_undone_in_any_order_but_never_over_newer_words() {
    let f = Fixture::new();
    let m = transcribed(&f);
    let changes = vec![passage(&f, &m, 0, "One"), passage(&f, &m, 1, "Two")];
    let (id, c) = propose(&f, changes);
    for change in &c {
        let applied = f.store.apply_change(&id, change, &[]).unwrap();
        assert!(applied.can_undo && applied.state == ChangeState::Applied);
    }
    assert_eq!(words(&f, &m), ["One", "Two"]);
    refused(f.store.apply_change(&id, &c[0], &[]));

    // The first one, although the second is newer.
    f.store.undo_change(&id, &c[0]).unwrap();
    assert_eq!(words(&f, &m), ["The budget is tight", "Two"]);
    assert!(!f.store.transcript(&m).unwrap().segments[0].edited);
    refused(f.store.undo_change(&id, &c[0]));

    let second = f.store.transcript(&m).unwrap().segments[1].id.clone();
    f.store.edit_segment(&second, "By a person").unwrap();
    refused(f.store.undo_change(&id, &c[1]));
    assert_eq!(words(&f, &m)[1], "By a person");
    // It was proposed for other words.
    f.store.apply_change(&id, &c[0], &[]).unwrap();
    let (id, c) = propose(&f, vec![passage(&f, &m, 0, "Late")]);
    let first = f.store.transcript(&m).unwrap().segments[0].id.clone();
    f.store.edit_segment(&first, "Meanwhile").unwrap();
    refused(f.store.apply_change(&id, &c[0], &[]));
}

#[test]
fn undoing_words_keeps_what_a_person_did_to_the_passage_since() {
    let f = Fixture::new();
    let (m, _) = f.meeting(1);
    let mut unsure = segment(0, Some(0), "The budget is tight");
    unsure.review = vec![ReviewReason::LowConfidence, ReviewReason::UncertainSpeaker];
    f.store
        .replace_transcript(&m.id, &speakers(2), &[unsure], &UsedModels::default())
        .unwrap();
    let (id, c) = propose(&f, vec![passage(&f, &m.id, 0, "Better")]);
    f.store.apply_change(&id, &c[0], &[]).unwrap();
    let now = || f.store.transcript(&m.id).unwrap();
    let (segment, second) = (now().segments[0].id.clone(), now().speakers[1].id.clone());
    f.store.reassign_segment(&segment, Some(&second)).unwrap();
    f.store.set_flag(&segment, true).unwrap();

    f.store.undo_change(&id, &c[0]).unwrap();
    let back = now().segments[0].clone();
    assert_eq!(back.text, "The budget is tight");
    assert_eq!(back.speaker_id, Some(second));
    assert_eq!(
        back.review,
        [ReviewReason::Manual, ReviewReason::LowConfidence]
    );
}

#[test]
fn speakers_are_renamed_and_merged() {
    let f = Fixture::new();
    let m = transcribed(&f);
    let s = f.store.transcript(&m).unwrap().speakers;
    let rename = ProposedChange::Speaker {
        meeting_id: m.clone(),
        meeting_title: String::new(),
        speaker_id: s[0].id.clone(),
        current_name: "Speaker 1".into(),
        new_name: "Ravi".into(),
    };
    let merge = ProposedChange::MergeSpeakers {
        meeting_id: m.clone(),
        meeting_title: String::new(),
        from_id: s[1].id.clone(),
        from_name: "Speaker 2".into(),
        into_id: s[0].id.clone(),
        into_name: "Ravi".into(),
    };
    let (id, c) = propose(&f, vec![rename, merge]);
    refused(f.store.apply_change(&id, &c[1], &[]));
    f.store.apply_change(&id, &c[0], &[]).unwrap();
    f.store.apply_change(&id, &c[1], &[]).unwrap();
    assert_eq!(f.store.transcript(&m).unwrap().speakers.len(), 1);

    let segment = f.store.transcript(&m).unwrap().segments[0].id.clone();
    f.store.edit_segment(&segment, "Newer").unwrap();
    refused(f.store.undo_change(&id, &c[1]));
    assert_eq!(words(&f, &m)[0], "Newer");
    f.store.undo(&m).unwrap();
    f.store.undo_change(&id, &c[1]).unwrap();
    f.store.undo_change(&id, &c[0]).unwrap();
    let back = f.store.transcript(&m).unwrap().speakers;
    assert_eq!(
        (back[0].name.as_str(), back[0].renamed),
        ("Speaker 1", false)
    );
    assert_eq!(back.len(), 2);
}

#[test]
fn a_summary_keeps_its_model_and_is_never_overwritten() {
    let f = Fixture::new();
    let m = transcribed(&f);
    let content = |overview: &str| SummaryContent {
        overview: overview.into(),
        key_points: vec!["A point".into()],
        decisions: vec![],
        actions: vec![],
    };
    let write = |overview: &str| {
        let c = content(overview);
        let summary = Summary {
            overview: c.overview,
            key_points: c.key_points,
            decisions: vec![],
            actions: vec![],
            at_ms: 7,
            model: used("writer"),
            outdated: false,
        };
        f.store.queue_summary(&m, true).unwrap();
        let read = f.store.transcript(&m).unwrap();
        f.store.save_summary(&read, &summary, None, true).unwrap();
    };
    let now = || f.store.summary(&m).unwrap().summary.unwrap();
    write("Old");
    let change = |before: &str, after: &str| ProposedChange::Summary {
        meeting_id: m.clone(),
        meeting_title: String::new(),
        before: content(before),
        after: content(after),
    };
    let (id, c) = propose(&f, vec![change("Old", "New"), change("Old", "Other")]);
    f.store.apply_change(&id, &c[0], &[]).unwrap();
    assert_eq!((now().overview.as_str(), now().at_ms), ("New", 7));
    assert_eq!(now().model, used("writer"));
    refused(f.store.apply_change(&id, &c[1], &[]));

    let segment = f.store.transcript(&m).unwrap().segments[0].id.clone();
    f.store.edit_segment(&segment, "Changed").unwrap();
    f.store.undo_change(&id, &c[0]).unwrap();
    assert_eq!(now().overview, "Old");
    assert!(now().outdated, "the words did change");

    f.store.apply_change(&id, &c[0], &[]).unwrap();
    f.store.queue_summary(&m, true).unwrap();
    refused(f.store.undo_change(&id, &c[0]));
    write("Written again");
    refused(f.store.undo_change(&id, &c[0]));
    assert_eq!(now().overview, "Written again");
}

#[test]
fn a_plan_is_applied_in_part_and_undone_whole() {
    let f = Fixture::new();
    let (a, b) = (transcribed(&f), transcribed(&f));
    let change = |id: &str, title: Option<&str>| LibraryChange {
        meeting_id: id.into(),
        current_title: "Quarterly review".into(),
        current_folder: None,
        new_title: title.map(Into::into),
        new_folder: Some("Clients".into()),
    };
    let plan = || ProposedChange::Library {
        plan: LibraryPlan {
            changes: vec![change(&a, Some("Budget")), change(&b, None)],
        },
    };
    let (id, c) = propose(&f, vec![plan(), plan()]);
    assert_eq!(
        code(f.store.apply_change(&id, &c[0], &[0, 1])),
        ErrorCode::InvalidInput
    );
    let applied = f.store.apply_change(&id, &c[0], &[1]).unwrap();
    let ProposedChange::Library { plan: left } = applied.what else {
        panic!()
    };
    assert_eq!(left.changes.len(), 1);
    assert_eq!(f.store.meeting(&a).unwrap().title, "Budget");
    assert_eq!(f.store.meeting(&b).unwrap().folder_id, None);
    refused(f.store.apply_change(&id, &c[1], &[]));

    f.store.undo_change(&id, &c[0]).unwrap();
    assert_eq!(f.store.meeting(&a).unwrap().title, "Quarterly review");
    assert!(
        f.store.title_is_free(&a).unwrap(),
        "nobody chose the old title"
    );
    assert!(f.store.folders().unwrap().is_empty());

    // A folder somebody uses meanwhile stays, and a newer title too.
    f.store.apply_change(&id, &c[1], &[1]).unwrap();
    let folder = f.store.folders().unwrap()[0].id.clone();
    f.store.set_meeting_folder(&b, Some(&folder)).unwrap();
    f.store.rename_meeting(&a, "Mine").unwrap();
    refused(f.store.undo_change(&id, &c[1]));
    assert_eq!(f.store.meeting(&a).unwrap().folder_id, Some(folder));
    f.store.rename_meeting(&a, "Budget").unwrap();
    f.store.undo_change(&id, &c[1]).unwrap();
    assert_eq!(f.store.folders().unwrap()[0].meeting_count, 1);
}

#[test]
fn a_folder_that_seems_empty_says_why_it_stays() {
    let f = Fixture::new();
    let m = transcribed(&f);
    let create = ProposedChange::CreateFolder { name: "New".into() };
    let (id, c) = propose(&f, vec![create]);
    f.store.apply_change(&id, &c[0], &[]).unwrap();
    let folder = f.store.folders().unwrap()[0].clone();
    f.store.set_meeting_folder(&m, Some(&folder.id)).unwrap();
    let shown = f.store.undo_change(&id, &c[0]).unwrap_err();
    assert!(!shown.message.contains("Trash"), "{}", shown.message);

    f.store.trash_meeting(&m).unwrap();
    assert_eq!(f.store.folders().unwrap()[0].meeting_count, 0);
    let hidden = f.store.undo_change(&id, &c[0]).unwrap_err();
    assert_eq!(hidden.code, ErrorCode::InvalidState);
    assert!(
        hidden.message.contains("in the Trash"),
        "{}",
        hidden.message
    );
    assert_eq!(f.store.folders().unwrap().len(), 1, "it stays");
}

#[test]
fn folders_are_changed_and_put_back() {
    let f = Fixture::new();
    let m = transcribed(&f);
    let folder = f.store.create_folder("Work").unwrap().id;
    f.store.set_meeting_folder(&m, Some(&folder)).unwrap();
    let create = ProposedChange::CreateFolder { name: "New".into() };
    let rename = ProposedChange::RenameFolder {
        folder_id: folder.clone(),
        current_name: "Work".into(),
        new_name: "Office".into(),
    };
    let delete = ProposedChange::DeleteFolder {
        folder_id: folder.clone(),
        name: "Work".into(),
    };
    let (id, c) = propose(&f, vec![create, rename, delete]);
    let names = || -> Vec<String> {
        f.store
            .folders()
            .unwrap()
            .into_iter()
            .map(|f| f.name)
            .collect()
    };
    f.store.apply_change(&id, &c[0], &[]).unwrap();
    f.store.apply_change(&id, &c[1], &[]).unwrap();
    assert_eq!(names(), ["New", "Office"]);
    refused(f.store.apply_change(&id, &c[2], &[]));
    f.store.undo_change(&id, &c[1]).unwrap();

    f.store.apply_change(&id, &c[2], &[]).unwrap();
    assert_eq!(f.store.meeting(&m).unwrap().folder_id, None);
    let new = f.store.folders().unwrap()[0].id.clone();
    f.store.set_meeting_folder(&m, Some(&new)).unwrap();
    refused(f.store.undo_change(&id, &c[2]));
    refused(f.store.undo_change(&id, &c[0]));
    assert_eq!(names(), ["New"], "nothing was half undone");
    f.store.set_meeting_folder(&m, None).unwrap();
    f.store.undo_change(&id, &c[2]).unwrap();
    f.store.undo_change(&id, &c[0]).unwrap();
    assert_eq!(f.store.meeting(&m).unwrap().folder_id, Some(folder));
    assert_eq!(names(), ["Work"]);
}

#[test]
fn what_is_done_elsewhere_is_only_noted() {
    let f = Fixture::new();
    let m = transcribed(&f);
    let notes = ProposedChange::Notes {
        meeting_id: m.clone(),
        meeting_title: String::new(),
        spot: NotesSpot::End,
        before: String::new(),
        markdown: "x".into(),
    };
    let meeting = MeetingRef {
        meeting_id: m.clone(),
        title: String::new(),
    };
    let again = ProposedChange::TranscribeAgain { meeting };
    let (id, c) = propose(&f, vec![notes, again, passage(&f, &m, 0, "x")]);
    assert_eq!(
        code(f.store.apply_change(&id, &c[0], &[])),
        ErrorCode::Internal
    );
    let undo = NotesUndo {
        before: serde_json::Value::Null,
        after: document(&[paragraph("x")]),
    };
    let settle =
        |change: &str, to, notes: Option<&NotesUndo>| f.store.settle_change(&id, change, to, notes);
    refused(f.store.notes_change_undo(&id, &c[0]));
    let bad = NotesUndo {
        before: serde_json::json!({ "type": "script" }),
        ..undo.clone()
    };
    assert!(settle(&c[0], ChangeState::Applied, Some(&bad)).is_err());
    assert!(
        settle(&c[0], ChangeState::Applied, Some(&undo))
            .unwrap()
            .can_undo
    );
    assert_eq!(f.store.notes_change_undo(&id, &c[0]).unwrap(), undo);
    refused(settle(&c[0], ChangeState::Rejected, None));
    assert!(!settle(&c[0], ChangeState::Undone, None).unwrap().can_undo);

    assert!(!settle(&c[1], ChangeState::Applied, None).unwrap().can_undo);
    refused(f.store.undo_change(&id, &c[1]));
    refused(settle(&c[2], ChangeState::Applied, None));
    settle(&c[2], ChangeState::Rejected, None).unwrap();
    refused(f.store.apply_change(&id, &c[2], &[]));
    // An id alone is not enough: it must belong to that answer.
    let (other, _) = propose(&f, vec![]);
    assert_eq!(
        code(f.store.undo_change(&other, &c[0])),
        ErrorCode::NotFound
    );
}

#[test]
fn passages_and_meetings_are_found() {
    let f = Fixture::new();
    let (old, new) = (transcribed(&f), transcribed(&f));
    let folder = f.store.create_folder("Work").unwrap().id;
    f.store.set_meeting_folder(&old, Some(&folder)).unwrap();
    let ids = |scope| -> Vec<String> {
        let found = f.store.meetings_in(&scope).unwrap();
        found.into_iter().map(|e| e.meeting_id).collect()
    };
    assert_eq!(ids(AssistantScope::All), [new.clone(), old.clone()]);
    assert_eq!(ids(AssistantScope::Folder { id: folder }), [old.as_str()]);
    let some = vec!["gone".into(), new.clone()];
    assert_eq!(ids(AssistantScope::Meetings { ids: some }), [new.as_str()]);

    let find = |meetings: &[String], words: &[&str], limit| {
        let words: Vec<String> = words.iter().map(|w| w.to_string()).collect();
        f.store.find_passages(meetings, &words, limit).unwrap()
    };
    let both = [old.clone(), new.clone()];
    let found = find(&both, &["BUDGET", "is"], 10);
    assert_eq!(found.len(), 4);
    assert_eq!((&found[0].meeting_id, &found[1].meeting_id), (&new, &old));
    assert!(found[1].score > found[2].score);
    assert_eq!(find(&both, &["is"], 1).len(), 1);
    assert!(find(&both, &[" ", ""], 10).is_empty());
    assert!(find(&[], &["budget"], 10).is_empty());
}
