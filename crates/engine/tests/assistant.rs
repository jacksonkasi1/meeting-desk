//! The Assistant from a question to a change that is made and taken back.

mod library;
#[allow(dead_code)]
mod support;

use md_engine::{Engine, Event};
use md_store::Store;
use md_types::*;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use support::*;

struct Desk {
    _b: Bench,
    engine: Engine,
    launch: String,
    rent: String,
    events: Arc<Mutex<Vec<&'static str>>>,
}

fn desk(answer: impl Fn(&Prompt) -> Result<String> + Send + Sync + 'static) -> Desk {
    let b = Bench::new();
    b.fakes.writer.says(answer);
    let store: Store = b.store();
    let rent = library::add(&store, &library::rent());
    let launch = library::add(&store, &library::launch());
    let settings = Settings {
        summary_model: "writer".into(),
        ..store.settings().unwrap()
    };
    store.save_settings(&settings).unwrap();
    let events: Arc<Mutex<Vec<&'static str>>> = Arc::default();
    let seen = events.clone();
    let tell = Arc::new(move |e| {
        seen.lock().unwrap().push(match e {
            Event::MeetingsChanged => "meetings",
            Event::SummariesChanged => "summaries",
            Event::AssistantChanged(_) => "assistant",
            _ => return,
        });
    });
    let providers = Arc::new(FakeProviders(b.fakes.clone()));
    let engine = Engine::start(store, providers, tell).unwrap();
    Desk {
        _b: b,
        engine,
        launch,
        rent,
        events,
    }
}

impl Desk {
    fn ask(&self, text: &str) -> AssistantMessage {
        self.wait(&self.begin(text))
    }

    fn begin(&self, text: &str) -> String {
        let ask = AssistantAsk {
            conversation_id: None,
            text: text.into(),
            scope: AssistantScope::All,
            focus: Some(AssistantFocus {
                meeting_id: self.launch.clone(),
                part: MeetingPart::Summary,
                selection: None,
                notes_block: None,
            }),
        };
        self.engine.ask_assistant(&ask).unwrap().info.id
    }

    fn wait(&self, conversation: &str) -> AssistantMessage {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            let all = self.engine.conversation(conversation).unwrap().messages;
            let last = all.into_iter().next_back().unwrap();
            match last.state {
                MessageState::Done => return last,
                MessageState::Failed { error } => panic!("{error:?}"),
                _ => assert!(Instant::now() < end, "no answer"),
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Kinds of events since the last call, each once.
    fn events(&self) -> Vec<&'static str> {
        let mut all = std::mem::take(&mut *self.events.lock().unwrap());
        all.sort_unstable();
        all.dedup();
        all
    }

    fn points(&self) -> usize {
        let summary = self.engine.summary(&self.launch).unwrap().summary;
        summary.unwrap().key_points.len()
    }
}

#[test]
fn a_change_is_made_only_when_applied_and_can_be_undone() {
    let d = desk(|_| Ok(r#"{"edits": [{"do": "remove", "line": "K3"}]}"#.into()));
    let answer = d.ask("Remove the point about lunch");
    let change = &answer.changes[0];
    assert_eq!(change.state, ChangeState::Proposed);
    assert_eq!(d.points(), 3, "nothing happens before a click");
    d.events();
    let (m, c) = (&answer.id, &change.id);
    let applied = d.engine.apply_assistant_change(m, c, &[]).unwrap();
    assert!(applied.state == ChangeState::Applied && applied.can_undo);
    assert_eq!(d.points(), 2);
    assert_eq!(d.events(), ["assistant", "summaries"]);
    assert!(d.engine.apply_assistant_change(m, c, &[]).is_err());
    d.engine.undo_assistant_change(m, c).unwrap();
    assert_eq!(d.points(), 3);
}

#[test]
fn part_of_a_plan_can_be_left_out_or_all_of_it_declined() {
    let d = desk(|_| Ok(r#"{"1": "Openings", "2": "Property"}"#.into()));
    let answer = d.ask("Make a folder for each project");
    let (m, c) = (&answer.id, &answer.changes[0].id);
    d.events();
    d.engine.apply_assistant_change(m, c, &[1]).unwrap();
    assert_eq!(d.events(), ["assistant", "meetings"]);
    let names = |d: &Desk| -> Vec<String> {
        let folders = d.engine.store.folders().unwrap();
        folders.into_iter().map(|f| f.name).collect()
    };
    assert_eq!(names(&d), ["Openings"]);

    let answer = d.ask("Make a folder for each project");
    let (m, c) = (&answer.id, &answer.changes[0].id);
    let declined = d.engine.reject_assistant_change(m, c).unwrap();
    assert_eq!(declined.state, ChangeState::Rejected);
    assert!(d.engine.apply_assistant_change(m, c, &[]).is_err());
    assert_eq!(names(&d), ["Openings"]);
}

#[test]
fn a_summary_is_written_after_one_click() {
    let d = desk(|_| {
        Ok(r#"{"overview": "New.", "key_points": [], "decisions": [], "actions": [], "title": "One two three"}"#.into())
    });
    let answer = d.ask("Write the summary again");
    let (m, c) = (&answer.id, &answer.changes[0].id);
    let applied = d.engine.apply_assistant_change(m, c, &[]).unwrap();
    assert!(applied.state == ChangeState::Applied && !applied.can_undo);
    let end = Instant::now() + Duration::from_secs(20);
    let written = || {
        let now = d.engine.summary(&d.launch).unwrap().summary;
        now.is_some_and(|s| s.overview == "New.")
    };
    while !written() {
        assert!(Instant::now() < end);
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn what_only_the_window_can_do_is_not_done_here() {
    let d = desk(|_| Err(AppError::internal("Not asked in this test.")));
    let answer = d.ask("Delete this meeting");
    let (m, c) = (&answer.id, &answer.changes[0].id);
    assert!(d.engine.apply_assistant_change(m, c, &[]).is_err());
    assert!(d.engine.store.meeting(&d.launch).is_ok());
    let settled = d
        .engine
        .settle_assistant_change(m, c, ChangeState::Applied, None)
        .unwrap();
    assert_eq!(settled.state, ChangeState::Applied);
}

#[test]
fn deleting_a_conversation_or_a_meeting_ends_what_is_written_about_it() {
    let d = desk(|_| Ok("They open in January.".into()));
    d._b.fakes
        .writer
        .endless
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let ask = AssistantAsk {
        conversation_id: None,
        text: "When do we open?".into(),
        scope: AssistantScope::All,
        focus: None,
    };
    let id = d.engine.ask_assistant(&ask).unwrap().info.id;
    let again = AssistantAsk {
        conversation_id: Some(id.clone()),
        ..ask.clone()
    };
    assert!(d.engine.ask_assistant(&again).is_err(), "one at a time");
    d.engine.delete_conversation(&id).unwrap();
    assert!(d.engine.conversations().unwrap().is_empty());

    let id = d.engine.ask_assistant(&ask).unwrap().info.id;
    let end = Instant::now() + Duration::from_secs(20);
    let before = d._b.fakes.writer.asked().len();
    d.engine.delete_meeting(&d.launch).unwrap();
    while d._b.fakes.writer.asked().len() <= before {
        assert!(Instant::now() < end);
        std::thread::sleep(Duration::from_millis(5));
    }
    d._b.fakes
        .writer
        .endless
        .store(false, std::sync::atomic::Ordering::SeqCst);
    d.wait(&id);
    let last = d._b.fakes.writer.asked().pop().unwrap();
    assert!(
        !last.material.contains("billboard"),
        "read again without it"
    );
}

#[test]
fn an_answer_goes_with_a_meeting_it_was_made_from() {
    let d = desk(|_| Ok("The landlord wants more.".into()));
    let id = d.begin("Who wants more?");
    let answer = d.wait(&id);
    assert!(answer.sources.iter().all(|s| s.meeting_id != d.rent));
    d.engine.delete_meeting(&d.rent).unwrap();
    assert_eq!(d.wait(&id).text, "");
}

#[test]
fn a_trashed_meeting_is_not_read_and_its_answers_come_back_with_it() {
    let d = desk(|p| {
        Ok(if p.material.contains("85,000") {
            "85,000 is asked."
        } else {
            "Nothing."
        }
        .into())
    });
    let id = d.begin("Who wants more?");
    let before = d.wait(&id).text;
    assert!(before.contains("85,000"));
    d.engine.trash_meeting(&d.rent).unwrap();
    assert_eq!(d.wait(&id).text, "");
    assert!(!d.ask("Who wants more?").text.contains("85,000"));
    d.engine.restore_meeting(&d.rent).unwrap();
    assert_eq!(d.wait(&id).text, before);
}

#[test]
fn a_meeting_that_goes_by_its_age_leaves_no_answer_behind_either() {
    let d = desk(|p| {
        Ok(if p.material.contains("85,000") {
            "85,000"
        } else {
            "Nothing."
        }
        .into())
    });
    let writer = &d._b.fakes.writer;
    let settings = Settings {
        transcript_retention_days: Some(30),
        ..d.engine.store.settings().unwrap()
    };
    d.engine.store.save_settings(&settings).unwrap();
    writer
        .endless
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let id = d.begin("Who wants more?");
    let end = Instant::now() + Duration::from_secs(20);
    while writer.asked().is_empty() {
        assert!(Instant::now() < end);
        std::thread::sleep(Duration::from_millis(5));
    }
    let created = d.engine.store.meeting(&d.launch).unwrap().created_at_ms;
    assert!(d.engine.sweep(created + 31 * 86_400_000).unwrap());
    writer
        .endless
        .store(false, std::sync::atomic::Ordering::SeqCst);
    let end = Instant::now() + Duration::from_secs(20);
    let last = loop {
        let last = d.engine.conversation(&id).unwrap().messages.pop().unwrap();
        if matches!(last.state, MessageState::Done | MessageState::Stopped) {
            break last;
        }
        assert!(Instant::now() < end);
        std::thread::sleep(Duration::from_millis(5));
    };
    assert!(!last.text.contains("85,000"));
}

#[test]
fn two_clicks_make_a_change_once() {
    for request in ["Write the summary again", "Transcribe this meeting again"] {
        let d = desk(|_| Err(AppError::internal("Not asked in this test.")));
        let answer = d.ask(request);
        // The invented meetings have no audio.
        let Some(change) = answer.changes.first() else {
            continue;
        };
        let clicks: Vec<_> = (0..8)
            .map(|_| {
                let (engine, m, c) = (d.engine.clone(), answer.id.clone(), change.id.clone());
                std::thread::spawn(move || engine.apply_assistant_change(&m, &c, &[]).is_ok())
            })
            .collect();
        let made = clicks
            .into_iter()
            .filter_map(|c| c.join().unwrap().then_some(()));
        assert_eq!(made.count(), 1, "{request}");
    }
}
