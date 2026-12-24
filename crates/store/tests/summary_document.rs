//! Summaries that a person changes.

mod common;

use common::*;
use md_store::*;
use md_types::*;
use serde_json::{json, Value};

fn transcribed(f: &Fixture) -> String {
    let (m, _) = f.meeting(1);
    let words = [segment(0, Some(0), "We start in May.")];
    f.store
        .replace_transcript(&m.id, &speakers(1), &words, &UsedModels::default())
        .unwrap();
    f.store
        .set_meeting_status(&m.id, MeetingStatus::Ready)
        .unwrap();
    m.id
}

fn summary(overview: &str) -> Summary {
    Summary {
        overview: overview.into(),
        key_points: vec!["A point".into()],
        decisions: vec![],
        actions: vec![ActionItem {
            text: "Send the plan".into(),
            owner: Some("Speaker 1".into()),
        }],
        at_ms: 7,
        model: used("writer"),
        outdated: false,
    }
}

fn write(f: &Fixture, id: &str, overview: &str, asked: bool) {
    f.store.queue_summary(id, asked).unwrap();
    let read = f.store.transcript(id).unwrap();
    f.store
        .save_summary(&read, &summary(overview), None, true)
        .unwrap();
}

fn read(f: &Fixture, id: &str) -> SummaryDocument {
    f.store.summary_document(id).unwrap()
}

fn now(f: &Fixture, id: &str) -> Summary {
    f.store.summary(id).unwrap().summary.unwrap()
}

/// Saves over what is there now.
fn edit(f: &Fixture, id: &str, doc: &Value) -> SummarySaved {
    f.store
        .save_summary_document(id, doc, read(f, id).revision)
        .unwrap()
}

/// What the model wrote, with another first line and a section of its own.
fn mine(f: &Fixture, id: &str) -> Value {
    let mut doc = read(f, id).doc.unwrap();
    let content = doc["content"].as_array_mut().unwrap();
    content[0] = paragraph("They agreed on Pondicherry.");
    content.last_mut().unwrap()["content"][0]["attrs"]["checked"] = true.into();
    content.push(json!({ "type": "heading", "attrs": { "level": 2 },
        "content": [{ "type": "text", "text": "Risks" }] }));
    content.push(paragraph("The rains"));
    doc
}

fn propose(f: &Fixture, id: &str, after: &SummaryContent) -> (String, String) {
    let s = now(f, id);
    let what = ProposedChange::Summary {
        meeting_id: id.into(),
        meeting_title: String::new(),
        before: SummaryContent {
            overview: s.overview,
            key_points: s.key_points,
            decisions: s.decisions,
            actions: s.actions,
        },
        after: after.clone(),
    };
    let ask = AssistantAsk {
        conversation_id: None,
        text: "Change it".into(),
        scope: AssistantScope::All,
        focus: None,
    };
    let (talk, answer) = f.store.ask_question(&ask).unwrap();
    let finished = FinishedAnswer {
        text: "Like this.".into(),
        state: MessageState::Done,
        sources: vec![],
        changes: vec![what],
        model: None,
        read: vec![],
    };
    assert!(f.store.finish_answer(&answer, finished).unwrap());
    let talk = f.store.conversation(&talk.info.id).unwrap();
    (answer, talk.messages.last().unwrap().changes[0].id.clone())
}

#[test]
fn an_edited_summary_is_kept_whole_and_read_everywhere() {
    let f = Fixture::new();
    let id = transcribed(&f);
    assert_eq!(read(&f, &id).doc, None);
    write(&f, &id, "They agreed.", true);
    let first = read(&f, &id);
    assert!(!first.edited && first.versions.is_empty());

    let doc = mine(&f, &id);
    let saved = edit(&f, &id, &doc);
    assert!(!saved.replaced && saved.revision > first.revision);
    let f = f.reopen();
    let second = read(&f, &id);
    assert_eq!(second.doc.as_ref(), Some(&doc));
    assert!(second.edited);
    // What the model wrote can be brought back.
    assert_eq!(second.versions.len(), 1);
    assert_eq!(second.versions[0].opening, "They agreed.");
    assert_eq!(
        (second.versions[0].at_ms, second.versions[0].edited),
        (7, false)
    );

    let s = now(&f, &id);
    assert_eq!(s.overview, "They agreed on Pondicherry.");
    assert_eq!(s.key_points, ["A point", "The rains"]);
    assert_eq!(s.actions[0].owner.as_deref(), Some("Speaker 1"));
    assert_eq!(s.model, used("writer"));
    let blocks = f.store.summary_blocks(&id).unwrap();
    assert!(blocks.contains(&"## Risks".to_owned()));
    assert!(blocks.contains(&"- [x] Send the plan (Speaker 1)".to_owned()));

    let found = |text: &str| {
        let query = MeetingQuery {
            text: Some(text.into()),
            ..Default::default()
        };
        let items = f.store.list_meetings(&query).unwrap();
        items
            .into_iter()
            .next()
            .map(|i| (i.match_count, i.match_excerpt.unwrap()))
    };
    let (count, excerpt) = found("the RAINS").unwrap();
    assert_eq!(count, 1);
    assert!(excerpt.contains("The rains"));
    let about = f.store.library_entries(1).unwrap().remove(0).about;
    assert_eq!(about, "They agreed on Pondicherry.");
    // Nothing readable on the disk.
    for path in files_under(&f.data()).iter().filter(|p| p.is_file()) {
        let bytes = std::fs::read(path).unwrap();
        assert!(!bytes.windows(11).any(|w| w == b"Pondicherry"));
    }

    f.store.delete_meeting(&id).unwrap();
    assert_eq!(f.count("SELECT count(*) FROM summary_versions"), 0);
}

#[test]
fn a_new_summary_never_loses_an_edited_one() {
    let f = Fixture::new();
    let id = transcribed(&f);
    write(&f, &id, "Old.", false);
    let doc = mine(&f, &id);
    edit(&f, &id, &doc);
    // Nobody asked for this one.
    write(&f, &id, "By itself.", false);
    assert_eq!(read(&f, &id).doc.as_ref(), Some(&doc));
    assert!(matches!(
        f.store.summary(&id).unwrap().state,
        SummaryState::Idle
    ));

    let seen = read(&f, &id).revision;
    write(&f, &id, "Asked for.", true);
    let new = read(&f, &id);
    assert!(!new.edited);
    assert_eq!(now(&f, &id).overview, "Asked for.");
    assert_eq!(new.versions.len(), 2);
    assert!(new.versions[0].edited);

    // A window that has not noticed saves what it still shows.
    let late = json!({ "type": "doc", "content": [paragraph("Late words")] });
    let saved = f.store.save_summary_document(&id, &late, seen).unwrap();
    assert!(saved.replaced);
    assert_eq!(saved.revision, new.revision);
    assert_eq!(now(&f, &id).overview, "Asked for.");
    let versions = read(&f, &id).versions;
    assert_eq!(versions[0].opening, "Late words");

    let back = f
        .store
        .restore_summary_version(&id, versions[1].id)
        .unwrap();
    assert_eq!(back.doc.as_ref(), Some(&doc));
    assert_eq!(back.versions.len(), 3);
    assert_eq!(back.versions[0].opening, "Asked for.");
    assert!(back.revision > new.revision);
    let gone = f.store.restore_summary_version(&id, versions[1].id);
    assert_eq!(code(gone), ErrorCode::NotFound);
    let other = transcribed(&f);
    let foreign = f.store.restore_summary_version(&other, back.versions[0].id);
    assert_eq!(code(foreign), ErrorCode::NotFound);
}

#[test]
fn an_earlier_summary_can_be_read_without_changing_anything() {
    let f = Fixture::new();
    let id = transcribed(&f);
    write(&f, &id, "Old.", false);
    let written = read(&f, &id).doc.unwrap();
    let doc = mine(&f, &id);
    edit(&f, &id, &doc);
    write(&f, &id, "New.", true);
    let before = read(&f, &id);
    let [edited, first] = [0, 1].map(|i| before.versions[i].id);

    // One that a person changed, and one that a model wrote.
    assert_eq!(f.store.summary_version(&id, edited).unwrap(), doc);
    assert_eq!(f.store.summary_version(&id, first).unwrap(), written);
    let after = read(&f, &id);
    assert_eq!((after.revision, after.doc), (before.revision, before.doc));
    assert_eq!(after.versions.len(), before.versions.len());

    let other = transcribed(&f);
    write(&f, &other, "Other.", false);
    for (meeting, version) in [(&id, 999), (&other, first), (&"none".to_owned(), first)] {
        let refused = f.store.summary_version(meeting, version);
        assert_eq!(code(refused), ErrorCode::NotFound);
    }
    f.store.trash_meeting(&id).unwrap();
    let trashed = f.store.summary_version(&id, first);
    assert_eq!(code(trashed), ErrorCode::NotFound);
}

#[test]
fn an_edited_summary_and_earlier_ones_become_outdated() {
    let f = Fixture::new();
    let id = transcribed(&f);
    write(&f, &id, "Old.", true);
    let mut doc = mine(&f, &id);
    edit(&f, &id, &doc);
    assert!(!now(&f, &id).outdated);
    let segment = f.store.transcript(&id).unwrap().segments[0].id.clone();
    f.store.edit_segment(&segment, "In June.").unwrap();
    assert!(now(&f, &id).outdated);
    // Changing the words does not make it fit the transcript.
    doc["content"][0] = paragraph("Else");
    edit(&f, &id, &doc);
    assert!(now(&f, &id).outdated);
    let first = read(&f, &id).versions[0].id;
    f.store.restore_summary_version(&id, first).unwrap();
    assert!(now(&f, &id).outdated);
}

#[test]
fn the_assistant_changes_an_edited_summary_in_place_and_takes_it_back() {
    let f = Fixture::new();
    let id = transcribed(&f);
    write(&f, &id, "Old.", true);
    let doc = mine(&f, &id);
    edit(&f, &id, &doc);
    let s = now(&f, &id);
    let after = SummaryContent {
        overview: "Short.".into(),
        key_points: s.key_points,
        decisions: vec!["Go".into()],
        actions: s.actions,
    };
    let (message, change) = propose(&f, &id, &after);
    let preview = f.store.preview_summary(&id, &after).unwrap();
    assert_eq!(
        read(&f, &id).doc.as_ref(),
        Some(&doc),
        "a preview changes nothing"
    );
    f.store.apply_change(&message, &change, &[]).unwrap();
    let applied = read(&f, &id);
    assert_eq!(applied.doc.as_ref(), Some(&preview));
    assert_eq!(now(&f, &id).overview, "Short.");
    let blocks = f.store.summary_blocks(&id).unwrap();
    for kept in [
        "## Risks",
        "The rains",
        "- [x] Send the plan (Speaker 1)",
        "- Go",
    ] {
        assert!(blocks.iter().any(|b| b == kept), "{kept}");
    }
    f.store.undo_change(&message, &change).unwrap();
    assert_eq!(read(&f, &id).doc.as_ref(), Some(&doc));

    f.store.apply_change(&message, &change, &[]).unwrap();
    edit(
        &f,
        &id,
        &json!({ "type": "doc", "content": [paragraph("Newer")] }),
    );
    let refused = f.store.undo_change(&message, &change);
    assert_eq!(code(refused), ErrorCode::InvalidState);
    assert_eq!(now(&f, &id).overview, "Newer");
}

#[test]
fn a_change_to_a_summary_as_written_is_not_undone_over_a_person_s_words() {
    let f = Fixture::new();
    let id = transcribed(&f);
    write(&f, &id, "Old.", true);
    let after = SummaryContent {
        overview: "New.".into(),
        key_points: vec![],
        decisions: vec![],
        actions: vec![],
    };
    let (message, change) = propose(&f, &id, &after);
    f.store.apply_change(&message, &change, &[]).unwrap();
    assert!(!read(&f, &id).edited);
    edit(
        &f,
        &id,
        &json!({ "type": "doc", "content": [paragraph("New.")] }),
    );
    assert!(f.store.undo_change(&message, &change).is_err());
}

#[test]
fn a_summary_holds_only_what_it_may() {
    let f = Fixture::new();
    let id = transcribed(&f);
    let text = json!({ "type": "doc", "content": [paragraph("x")] });
    let none = f.store.save_summary_document(&id, &text, 0);
    assert_eq!(code(none), ErrorCode::InvalidState);
    write(&f, &id, "Old.", true);
    let picture = json!({ "type": "picture", "attrs": { "id": "a", "width": 1, "height": 1 } });
    for bad in [picture, json!({ "type": "iframe" })] {
        let doc = json!({ "type": "doc", "content": [bad] });
        assert_eq!(
            code(f.store.save_summary_document(&id, &doc, 1)),
            ErrorCode::InvalidInput
        );
    }
    // Everything may be deleted, which is not the same as no summary.
    edit(&f, &id, &Value::Null);
    let empty = read(&f, &id);
    assert!(empty.edited && empty.doc.is_some());
    assert_eq!(f.store.summary_backlog(1).unwrap().missing, 0);
}
