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
