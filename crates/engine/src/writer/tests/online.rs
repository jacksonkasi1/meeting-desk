//! Online models: used where a person chose them, and nowhere else.

use super::*;

fn connect(b: &Bench, summaries: bool) {
    b.change(|s| {
        s.online = OnlineSettings {
            connected: vec![OnlineApp::Codex],
            assistant: Some(OnlineModel {
                app: OnlineApp::Codex,
                id: "m".into(),
                name: "M".into(),
            }),
            summaries,
            ..OnlineSettings::default()
        }
    });
}

fn answered(b: &Bench) -> AssistantMessage {
    let id = b.question("Who discussed the start?").info.id;
    let is_done =
        |m: &AssistantMessage| matches!(m.state, MessageState::Done | MessageState::Failed { .. });
    b.wait("an answer", || is_done(&b.answer(&id)));
    b.answer(&id)
}

#[test]
fn the_assistant_goes_online_and_summaries_stay_here_until_asked_for() {
    let b = bench();
    connect(&b, false);
    answered(&b);
    assert_eq!(b.tried(), ["online-m"]);
    b.writer.ask(&b.meeting).unwrap();
    b.wait("a summary", || b.has_summary(&b.meeting));
    let summary = b.writer.summary(&b.meeting).unwrap().summary.unwrap();
    assert_ne!(summary.model.id, "online-m");

    connect(&b, true);
    b.writer.ask(&b.meeting).unwrap();
    b.wait("the summary of the online model", || {
        let summary = b.writer.summary(&b.meeting).unwrap().summary;
        summary.is_some_and(|s| s.model.id == "online-m")
    });
}

#[test]
fn pictures_of_the_notes_are_sent_only_after_the_person_agreed() {
    let b = bench();
    b.model.sees.store(true, Ordering::SeqCst);
    let mut data = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    data.extend([0, 0, 0, 2, 0, 0, 0, 2]);
    let added = b.store().add_note_picture(&b.meeting, &data).unwrap();
    let NoteFile::Picture { id, width, height } = added else {
        panic!("expected a picture");
    };
    let picture = serde_json::json!({ "type": "picture",
        "attrs": { "id": id, "width": width, "height": height } });
    let doc = serde_json::json!({ "type": "doc", "content": [picture] });
    b.store().save_notes_document(&b.meeting, &doc).unwrap();
    let sent = |b: &Bench| {
        b.writer.ask(&b.meeting).unwrap();
        let begun = b.asked();
        b.wait("a summary", || b.asked() > begun && !b.writer.is_writing());
        let labels: Vec<_> = lock(&b.model.pictures)
            .iter()
            .map(|p| (p.label.clone(), p.data.clone()))
            .collect();
        labels
    };

    connect(&b, true);
    assert_eq!(sent(&b), []);
    b.change(|s| s.online.pictures = true);
    assert_eq!(sent(&b), [("Picture 1 in the notes".to_owned(), data)]);
}

#[test]
fn a_failing_online_model_is_not_replaced_by_another() {
    let b = bench();
    connect(&b, false);
    *lock(&b.model.broken) = Some(ErrorCode::Network);
    let answer = answered(&b);
    assert!(
        matches!(answer.state, MessageState::Failed { error } if error.code == ErrorCode::Network)
    );
    assert!(b.tried().iter().all(|id| id == "online-m"));
}

#[test]
fn nothing_goes_online_while_internet_access_is_blocked() {
    let b = bench();
    connect(&b, true);
    b.change(|s| s.block_network = true);
    let ask = AssistantAsk {
        conversation_id: None,
        text: "Who discussed the start?".into(),
        scope: AssistantScope::All,
        focus: None,
    };
    let refused = b.writer.ask_assistant(&ask).unwrap_err();
    assert_eq!(refused.code, ErrorCode::Network);
    assert!(b.writer.ask(&b.meeting).is_err());
    assert_eq!(b.asked(), 0);
}

#[test]
fn a_selected_text_goes_online_only_after_a_person_said_so_for_it() {
    let b = bench();
    connect(&b, true);
    let ask = RewriteRequest {
        action: RewriteAction::Rephrase,
        instruction: String::new(),
        language: String::new(),
    };
    let revise = |b: &Bench| {
        let mark = b.writer.tidying_mark();
        b.writer.revise("We meet on Monday.", &ask, mark)
    };
    *lock(&b.model.says) = "On Monday we meet.".into();
    assert!(matches!(b.writer.reviser(), Ok(RewriteModel::Local { .. })));
    revise(&b).unwrap();
    assert!(b.tried().iter().all(|id| id != "online-m"));

    b.change(|s| s.online.rewrites = true);
    assert_eq!(
        b.writer.reviser().unwrap(),
        RewriteModel::Online {
            name: "Codex M".into()
        }
    );
    revise(&b).unwrap();
    assert_eq!(b.tried().last().map(String::as_str), Some("online-m"));
    // Never in place of it, and never around the block.
    b.change(|s| s.block_network = true);
    assert_eq!(b.writer.reviser().unwrap_err().code, ErrorCode::Network);
    assert_eq!(revise(&b).unwrap_err().code, ErrorCode::Network);
}
