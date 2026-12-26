mod index;
mod online;

use self::index::Reader;
use super::*;
use crate::assistant::LiveWords;
use crate::live::Room;
use md_store::{MemorySecretStore, NewMeeting, NewSegment};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

#[derive(Default)]
struct Model {
    loaded: AtomicBool,
    asked: AtomicU64,
    endless: AtomicBool,
    /// What it says before it goes on endlessly.
    begins: Mutex<String>,
    /// What it says instead of a summary.
    says: Mutex<String>,
    /// Loading fails with this.
    broken: Mutex<Option<ErrorCode>>,
    sees: AtomicBool,
    /// Pictures that came with the last request.
    pictures: Mutex<Vec<PromptPicture>>,
    /// What its description says it needs.
    memory: AtomicU64,
    /// Every model that was loaded or could not be.
    tried: Mutex<Vec<String>>,
    /// The model for searching by meaning, which most tests do not have.
    reader: Arc<Reader>,
}

/// The last says whether this one is in memory.
struct Fake(Arc<Model>, ModelDescriptor, bool);

impl ModelProvider for Fake {
    fn descriptor(&self) -> &ModelDescriptor {
        &self.1
    }
    fn load(&mut self) -> Result<()> {
        Ok(())
    }
    fn unload(&mut self) {}
    fn health(&self) -> Health {
        Health::Loaded
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        if self.2 {
            self.0.loaded.store(false, Ordering::SeqCst);
        }
    }
}

impl TextProvider for Fake {
    fn context_tokens(&self) -> u32 {
        8192
    }
    fn sees_pictures(&self) -> bool {
        self.0.sees.load(Ordering::SeqCst)
    }
    fn count_tokens(&mut self, text: &str, _: &CancelToken) -> Result<u32> {
        if !self.0.loaded.load(Ordering::SeqCst) {
            lock(&self.0.tried).push(self.1.id.clone());
            if let Some(code) = *lock(&self.0.broken) {
                return Err(AppError::new(code, "It could not be loaded."));
            }
        }
        self.0.loaded.store(true, Ordering::SeqCst);
        self.2 = true;
        Ok(text.len() as u32 / 4)
    }
    fn generate_live(
        &mut self,
        prompt: &Prompt,
        so_far: &mut dyn FnMut(&str),
        cancel: &CancelToken,
    ) -> Result<String> {
        let begins = lock(&self.0.begins).clone();
        if !begins.is_empty() {
            so_far(&begins);
        }
        let text = self.generate(prompt, cancel)?;
        so_far(&text);
        Ok(text)
    }
    fn generate(&mut self, prompt: &Prompt, cancel: &CancelToken) -> Result<String> {
        prompt.pictures.clone_into(&mut lock(&self.0.pictures));
        self.0.asked.fetch_add(1, Ordering::SeqCst);
        while self.0.endless.load(Ordering::SeqCst) {
            cancel.check()?;
            std::thread::sleep(Duration::from_millis(2));
        }
        let says = lock(&self.0.says).clone();
        if !says.is_empty() {
            return Ok(says);
        }
        Ok(r#"{"overview": "Fine.", "key_points": [], "decisions": [], "actions": [], "title": "One two three"}"#.into())
    }
}

struct OnlyText(Arc<Model>);

fn none<T>() -> Result<T> {
    Err(AppError::internal("Not in this test."))
}

impl Providers for OnlyText {
    fn speech(&self, _: &str, _: bool) -> Result<Box<dyn SpeechToTextProvider>> {
        none()
    }
    fn diarizer(&self, _: &str) -> Result<Box<dyn SpeakerDiarizationProvider>> {
        none()
    }
    fn embedder(&self, _: &str) -> Result<Box<dyn SpeakerEmbeddingProvider>> {
        none()
    }
    fn vad(&self) -> Result<Box<dyn VoiceActivityProvider>> {
        none()
    }
    fn text(&self, id: &str, _: bool) -> Result<Box<dyn TextProvider>> {
        let descriptor = serde_json::from_str::<ModelDescriptor>(
            r#"{"id": "w", "name": "W", "version": "1", "purpose": "summary", "runtime": "",
                "languages": [], "platforms": [], "memoryBytes": 0, "gpu": false,
                "wordTimestamps": false, "license": "", "files": []}"#,
        );
        let descriptor = ModelDescriptor {
            id: id.into(),
            memory_bytes: self.0.memory.load(Ordering::SeqCst),
            ..descriptor.unwrap()
        };
        Ok(Box::new(Fake(self.0.clone(), descriptor, false)))
    }
    fn online(&self, model: &OnlineModel) -> Result<Box<dyn TextProvider>> {
        self.text(&format!("online-{}", model.id), false)
    }
    fn meaning(&self, id: &str, _: bool) -> Result<Box<dyn MeaningProvider>> {
        self.0.reader.model(id, self.text(id, false)?.descriptor())
    }
}

struct Bench {
    model: Arc<Model>,
    queue: Queue,
    writer: Writer,
    meeting: String,
    notices: Arc<Mutex<Vec<AppError>>>,
    /// Answers while they were written.
    texts: Arc<Mutex<Vec<String>>>,
    secrets: Arc<MemorySecretStore>,
    live: Arc<Mutex<Option<LiveWords>>>,
    index_news: Arc<AtomicU64>,
    dir: tempfile::TempDir,
}

fn meeting(store: &Store) -> String {
    let new = NewMeeting {
        title: "A".into(),
        origin: MeetingOrigin::Recorded,
        source_name: None,
        language: None,
        expected_speakers: None,
    };
    let (m, _) = store
        .create_meeting(new, RecoveryPolicy::Recoverable, &[])
        .unwrap();
    let said = NewSegment {
        track_index: 0,
        start_ms: 0,
        end_ms: 1000,
        speaker: None,
        text: "We start in May. ".repeat(20),
        language: None,
        review: vec![],
    };
    store
        .replace_transcript(&m.id, &[], &[said], &UsedModels::default())
        .unwrap();
    store
        .set_meeting_status(&m.id, MeetingStatus::Ready)
        .unwrap();
    m.id
}

fn bench() -> Bench {
    bench_with(Duration::from_millis(100))
}

fn bench_with(first_delay: Duration) -> Bench {
    let dir = tempfile::tempdir().unwrap();
    let secrets = Arc::new(MemorySecretStore::new());
    let store = Store::open(&dir.path().join("data"), secrets.clone()).unwrap();
    let meeting = meeting(&store);
    let model: Arc<Model> = Arc::default();
    let providers = Arc::new(OnlyText(model.clone()));
    let notices: Arc<Mutex<Vec<AppError>>> = Arc::default();
    let seen = notices.clone();
    let texts: Arc<Mutex<Vec<String>>> = Arc::default();
    let read = texts.clone();
    let index_news: Arc<AtomicU64> = Arc::default();
    let news = index_news.clone();
    let events: Events = Arc::new(move |e| match e {
        Event::Notice(n) => lock(&seen).push(n),
        Event::AssistantWriting(w) => lock(&read).push(w.text),
        Event::SearchIndexChanged => {
            news.fetch_add(1, Ordering::SeqCst);
        }
        _ => {}
    });
    let queue = Queue::new(store.clone(), providers.clone(), events.clone());
    let live: Arc<Mutex<Option<LiveWords>>> = Arc::default();
    let heard = live.clone();
    let mut writer = Writer::new(
        store,
        providers,
        events,
        queue.clone(),
        Arc::new(move || lock(&heard).clone()),
    );
    let inner = Arc::get_mut(&mut writer.0).unwrap();
    inner.first_delay = first_delay;
    inner.quiet = Duration::ZERO;
    queue.spawn();
    writer.spawn();
    Bench {
        model,
        queue,
        writer,
        meeting,
        notices,
        texts,
        secrets,
        live,
        index_news,
        dir,
    }
}

impl Bench {
    fn store(&self) -> &Store {
        &self.writer.0.store
    }

    fn change(&self, change: impl FnOnce(&mut Settings)) {
        let mut settings = self.store().settings().unwrap();
        change(&mut settings);
        self.store().save_settings(&settings).unwrap();
        self.queue.wake();
    }

    /// Queues it as a new transcript does.
    fn transcribed(&self, id: &str) {
        assert!(queue_automatic(self.store(), &*self.writer.0.providers, id).unwrap());
        self.queue.wake();
    }

    fn has_summary(&self, id: &str) -> bool {
        self.writer.summary(id).unwrap().summary.is_some()
    }

    fn sql(&self, sql: &str) {
        use md_store::SecretStore;
        let key = self.secrets.get("database-key").unwrap().unwrap();
        let hex: String = key.iter().map(|b| format!("{b:02x}")).collect();
        let db = rusqlite::Connection::open(self.dir.path().join("data/meeting-desk.db")).unwrap();
        db.execute_batch(&format!(
            "PRAGMA key = \"x'{hex}'\"; PRAGMA busy_timeout = 5000; {sql}"
        ))
        .unwrap();
    }

    fn tried(&self) -> Vec<String> {
        lock(&self.model.tried).clone()
    }

    fn asked(&self) -> u64 {
        self.model.asked.load(Ordering::SeqCst)
    }

    fn is_loaded(&self) -> bool {
        self.model.loaded.load(Ordering::SeqCst)
    }

    fn wait(&self, what: &str, done: impl Fn() -> bool) {
        let end = Instant::now() + Duration::from_secs(10);
        while !done() {
            assert!(Instant::now() < end, "timed out: {what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// "Who" makes it a question and "discussed" one about the meetings, both
    /// without asking the model.
    fn question(&self, text: &str) -> Conversation {
        let ask = AssistantAsk {
            conversation_id: None,
            text: text.into(),
            scope: AssistantScope::All,
            focus: None,
        };
        self.writer.ask_assistant(&ask).unwrap()
    }

    fn answer(&self, conversation: &str) -> AssistantMessage {
        let messages = self.store().conversation(conversation).unwrap().messages;
        messages.into_iter().next_back().unwrap()
    }

    fn state(&self) -> SummaryState {
        self.writer.summary(&self.meeting).unwrap().state
    }

    fn write_endlessly(&self) {
        self.model.endless.store(true, Ordering::SeqCst);
        self.writer.ask(&self.meeting).unwrap();
        self.wait("writing", || self.asked() > 0);
    }

    fn finishes(&self) {
        self.model.endless.store(false, Ordering::SeqCst);
        self.wait("a summary", || {
            self.writer
                .summary(&self.meeting)
                .unwrap()
                .summary
                .is_some()
        });
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        self.queue.shutdown();
    }
}

#[test]
fn a_recording_interrupts_writing_and_keeps_it_waiting() {
    let b = bench();
    b.write_endlessly();
    b.queue.set_recording(true);
    b.wait("the model to leave", || !b.is_loaded());
    std::thread::sleep(Duration::from_millis(100));
    assert!(matches!(b.state(), SummaryState::Waiting));
    assert_eq!(b.asked(), 1);
    // A question is answered beside it, and the summary waits on.
    let id = b.question("Who starts, as we discussed?").info.id;
    b.wait("the question", || b.asked() == 2);
    b.model.endless.store(false, Ordering::SeqCst);
    b.wait("the answer", || b.answer(&id).state == MessageState::Done);
    std::thread::sleep(Duration::from_millis(100));
    assert!(matches!(b.state(), SummaryState::Waiting));
    assert!(b.is_loaded(), "kept for the next question");

    b.queue.set_recording(false);
    b.finishes();
}

#[test]
fn live_words_begin_once_the_model_has_left() {
    let b = bench();
    b.write_endlessly();
    let room = b.queue.reserve_for_live();
    room.clear(&("s".into(), true), &CancelToken::default());
    assert!(!b.is_loaded());
    assert!(matches!(b.state(), SummaryState::Waiting));
    drop(room);
    b.finishes();
}

#[test]
fn a_recording_that_starts_only_delays_an_answer() {
    let b = bench();
    b.model.endless.store(true, Ordering::SeqCst);
    let id = b.question("Who starts, as we discussed?").info.id;
    b.wait("the question", || b.asked() > 0);
    b.queue.set_recording(true);
    b.wait("the second attempt", || b.asked() > 1);
    b.model.endless.store(false, Ordering::SeqCst);
    b.wait("the answer", || b.answer(&id).state == MessageState::Done);
    assert_eq!(b.tried().len(), 2, "the memory was given back");
}

fn live(state: LiveState, meeting_id: &str) -> LiveWords {
    let line = LiveLine {
        id: 1,
        start_ms: 0,
        text: "The keys are with Asha.".into(),
        settled: true,
        speaker: None,
    };
    LiveWords {
        running: true,
        words: LiveTranscript {
            meeting_id: meeting_id.into(),
            state,
            message: None,
            lines: vec![line],
        },
    }
}

#[test]
fn the_live_words_have_their_model_before_a_question_gets_one() {
    let b = bench();
    b.queue.set_recording(true);
    let room = b.queue.reserve_for_live();
    let id = b.question("Who has the keys?").info.id;
    std::thread::sleep(Duration::from_millis(150));
    assert!(b.tried().is_empty(), "nothing before the live words");
    *lock(&b.live) = Some(live(LiveState::Starting, &b.meeting));
    b.queue.wake();
    std::thread::sleep(Duration::from_millis(150));
    assert!(b.tried().is_empty());
    *lock(&b.live) = Some(live(LiveState::On, &b.meeting));
    b.queue.wake();
    b.wait("the answer", || b.answer(&id).state == MessageState::Done);
    // Another language may need another speech model.
    *lock(&b.live) = Some(live(LiveState::Starting, &b.meeting));
    b.queue.wake();
    b.wait("the model to leave", || !b.is_loaded());
    drop(room);
}

#[test]
fn too_little_memory_beside_a_recording_is_said_at_once() {
    let b = bench();
    b.model.memory.store(u64::MAX / 2, Ordering::SeqCst);
    b.queue.set_recording(true);
    let _room = b.queue.reserve_for_live();
    let refused = |id: &str| match b.answer(id).state {
        MessageState::Failed { error } => {
            assert_eq!(error.code, ErrorCode::InsufficientMemory);
            assert!(error.action.unwrap().contains("smaller summary model"));
            true
        }
        _ => false,
    };
    let id = b.question("Who starts, as we discussed?").info.id;
    b.wait("the reason", || refused(&id));
    assert!(b.tried().is_empty(), "not even tried");

    // It could fit, but other apps have taken the memory.
    b.model.memory.store(0, Ordering::SeqCst);
    *lock(&b.model.broken) = Some(ErrorCode::InsufficientMemory);
    *lock(&b.live) = Some(live(LiveState::On, &b.meeting));
    let id = b.question("Who starts, as we discussed?").info.id;
    b.wait("the reason", || refused(&id));
}

#[test]
fn the_model_leaves_when_the_recording_ends() {
    let b = bench();
    b.queue.set_recording(true);
    let id = b.question("Who starts, as we discussed?").info.id;
    b.wait("the answer", || b.answer(&id).state == MessageState::Done);
    assert!(b.is_loaded());
    b.queue.set_recording(false);
    b.wait("the model to leave", || !b.is_loaded());
}

#[test]
fn a_transcription_only_delays_an_answer() {
    let b = bench();
    b.model.endless.store(true, Ordering::SeqCst);
    let id = b.question("Who starts, as we discussed?").info.id;
    b.wait("the question", || b.asked() > 0);
    b.queue.text_turn().recall();
    b.wait("the second attempt", || b.asked() > 1);
    assert_eq!(b.tried().len(), 2, "the memory was given back");
    b.model.endless.store(false, Ordering::SeqCst);
    b.wait("the answer", || b.answer(&id).state == MessageState::Done);
}

#[test]
fn a_question_interrupts_a_summary_which_starts_again() {
    let b = bench();
    b.write_endlessly();
    let id = b.question("Who starts, as we discussed?").info.id;
    b.wait("the question", || b.asked() == 2);
    assert!(matches!(b.state(), SummaryState::Waiting));
    assert_eq!(b.answer(&id).state, MessageState::Writing);
    assert!(!b.has_summary(&b.meeting));
    b.finishes();
    assert_eq!(b.answer(&id).state, MessageState::Done);
    assert_eq!(b.asked(), 3, "the summary from its beginning");
    assert_eq!(b.tried().len(), 1, "with the model loaded once");
}

#[test]
fn questions_are_answered_in_order_with_the_model_loaded_once() {
    let b = bench();
    let ids: Vec<_> = (0..4)
        .map(|_| b.question("Who starts, as we discussed?").info.id)
        .collect();
    for id in &ids {
        b.wait("the answer", || b.answer(id).state == MessageState::Done);
    }
    let answer = b.answer(&ids[0]);
    assert_eq!(answer.model.unwrap().name.as_deref(), Some("W"));
    assert_eq!(b.tried().len(), 1);
}

#[test]
fn a_stopped_answer_keeps_its_text_and_can_be_asked_for_again() {
    let b = bench();
    b.model.endless.store(true, Ordering::SeqCst);
    *lock(&b.model.begins) = "We start in".into();
    let first = b.question("Who starts, as we discussed?").info.id;
    let second = b.question("And when?").info.id;
    b.wait("some text", || !lock(&b.texts).is_empty());
    b.writer.stop_assistant(&second).unwrap();
    b.writer.stop_assistant(&first).unwrap();
    let answer = b.answer(&first);
    assert_eq!(answer.state, MessageState::Stopped);
    assert_eq!(answer.text, "We start in");
    assert_eq!(b.answer(&second).text, "");
    b.wait("the end", || !b.writer.is_writing());
    assert_eq!(b.answer(&first).state, MessageState::Stopped);
    assert_eq!(b.asked(), 1, "the second was never begun");
    b.writer.stop_assistant(&first).unwrap();

    b.model.endless.store(false, Ordering::SeqCst);
    let again = b.writer.retry_assistant(&answer.id).unwrap();
    assert_eq!(again.messages.len(), 2);
    b.wait("the answer", || {
        b.answer(&first).state == MessageState::Done
    });
    assert!(b.answer(&first).text.contains("Fine."));
}

#[test]
fn a_question_fails_with_the_reason_when_the_model_cannot_be_loaded() {
    let b = bench();
    *lock(&b.model.broken) = Some(ErrorCode::InsufficientMemory);
    let id = b.question("Who starts, as we discussed?").info.id;
    b.wait("the reason", || {
        matches!(b.answer(&id).state, MessageState::Failed { error } if error.code == ErrorCode::InsufficientMemory)
    });
    assert!(lock(&b.notices).is_empty());
    *lock(&b.model.broken) = None;
    b.writer.retry_assistant(&b.answer(&id).id).unwrap();
    b.wait("the answer", || b.answer(&id).state == MessageState::Done);
}

#[test]
fn quitting_keeps_what_was_written() {
    let b = bench();
    b.model.endless.store(true, Ordering::SeqCst);
    *lock(&b.model.begins) = "We start in".into();
    let id = b.question("Who starts, as we discussed?").info.id;
    b.wait("some text", || !lock(&b.texts).is_empty());
    b.queue.shutdown();
    b.wait("the end", || !b.writer.is_writing());
    let answer = b.answer(&id);
    assert_eq!(answer.state, MessageState::Stopped);
    assert_eq!(answer.text, "We start in");
}

#[test]
fn an_idle_model_is_unloaded() {
    let b = bench();
    let store = &b.writer.0.store;
    let settings = Settings {
        idle_unload_seconds: 0,
        ..store.settings().unwrap()
    };
    store.save_settings(&settings).unwrap();
    b.writer.ask(&b.meeting).unwrap();
    b.finishes();
    b.wait("the model to leave", || !b.is_loaded());
}

#[test]
fn a_model_that_cannot_be_loaded_is_no_fault_of_the_meetings() {
    let b = bench();
    *lock(&b.model.broken) = Some(ErrorCode::InsufficientMemory);
    let second = meeting(b.store());
    b.transcribed(&b.meeting);
    b.transcribed(&second);
    b.wait("several attempts", || b.tried().len() >= 3);
    for id in [&b.meeting, &second] {
        let state = b.writer.summary(id).unwrap().state;
        assert!(matches!(state, SummaryState::Waiting), "{state:?}");
    }
    assert!(!b.queue.text_turn().is_held(), "the memory is given back");
    assert_eq!(lock(&b.notices).len(), 1);

    // By hand the reason comes at once, and only for that meeting.
    b.writer.ask(&second).unwrap();
    b.wait("the reason", || {
        let state = b.writer.summary(&second).unwrap().state;
        matches!(state, SummaryState::Failed { error } if error.code == ErrorCode::InsufficientMemory)
    });
    assert!(matches!(b.state(), SummaryState::Waiting));
    assert_eq!(lock(&b.notices).len(), 1);

    *lock(&b.model.broken) = None;
    b.finishes();
    assert!(lock(&b.writer.0.rest).is_none());
}

#[test]
fn another_model_does_not_wait_for_the_one_that_failed() {
    let b = bench_with(Duration::from_secs(600));
    *lock(&b.model.broken) = Some(ErrorCode::WorkerCrashed);
    b.transcribed(&b.meeting);
    b.wait("the notice", || !lock(&b.notices).is_empty());
    *lock(&b.model.broken) = None;
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(b.tried().len(), 1, "it waits");
    b.change(|s| s.summary_model = "light".into());
    b.finishes();
    assert_eq!(b.tried()[1], "light");
}

#[test]
fn choosing_the_failed_model_again_ends_the_wait_once_it_loads() {
    let b = bench_with(Duration::from_secs(600));
    *lock(&b.model.broken) = Some(ErrorCode::InsufficientMemory);
    b.transcribed(&b.meeting);
    b.wait("the notice", || !lock(&b.notices).is_empty());
    *lock(&b.model.broken) = None;
    let chosen = b.store().settings().unwrap().summary_model;
    b.writer.try_model(&chosen, || Ok(())).unwrap();
    b.finishes();
}

#[test]
fn what_cannot_be_saved_is_not_written_over_and_over() {
    let b = bench();
    b.sql(
        "CREATE TRIGGER full BEFORE UPDATE ON summaries WHEN NEW.state <> 'waiting'
         BEGIN SELECT RAISE(ABORT, 'full'); END;",
    );
    b.writer.ask(&b.meeting).unwrap();
    b.wait("the notice", || !lock(&b.notices).is_empty());
    std::thread::sleep(Duration::from_millis(500));
    assert!(b.asked() <= 4, "{} times", b.asked());
    assert_eq!(lock(&b.notices).len(), 1);
    b.sql("DROP TRIGGER full;");
    b.finishes();
}

#[test]
fn naming_alone_gives_a_title_and_no_summary() {
    let b = bench();
    b.change(|s| s.auto_summary = false);
    b.model.endless.store(true, Ordering::SeqCst);
    b.transcribed(&b.meeting);
    b.wait("the question", || b.asked() > 0);
    assert!(matches!(b.state(), SummaryState::Idle), "no summary comes");
    b.model.endless.store(false, Ordering::SeqCst);
    let title = || b.store().meeting(&b.meeting).unwrap().title;
    b.wait("a title", || title() == "One two three");
    assert!(!b.has_summary(&b.meeting));

    // A person's own title leaves nothing to do.
    b.store().rename_meeting(&b.meeting, "Mine").unwrap();
    let queued = queue_automatic(b.store(), &*b.writer.0.providers, &b.meeting);
    assert!(!queued.unwrap());
}

#[test]
fn settings_count_when_it_is_written_and_a_person_s_wish_always() {
    let b = bench();
    b.queue.set_recording(true);
    b.transcribed(&b.meeting);
    let (named, asked) = (meeting(b.store()), meeting(b.store()));
    b.transcribed(&named);
    b.writer.ask(&asked).unwrap();
    b.store().rename_meeting(&b.meeting, "Mine").unwrap();
    b.change(|s| s.auto_summary = false);
    b.queue.set_recording(false);
    b.wait("the end", || b.store().next_summary().unwrap().is_none());
    assert_eq!(b.asked(), 2, "nothing is wanted for the first");
    assert!(!b.has_summary(&b.meeting) && !b.has_summary(&named));
    assert_eq!(b.store().meeting(&named).unwrap().title, "One two three");
    assert!(b.has_summary(&asked));
}

#[test]
fn a_new_model_takes_over_from_the_one_that_is_writing() {
    let b = bench();
    b.write_endlessly();
    let save = || {
        assert!(!b.queue.text_turn().is_held());
        b.change(|s| s.summary_model = "light".into());
        Ok(())
    };
    let old = b.store().settings().unwrap().summary_model;
    b.writer.try_model("light", save).unwrap();
    b.finishes();
    let summary = b.writer.summary(&b.meeting).unwrap().summary.unwrap();
    assert_eq!(summary.model.id, "light");
    assert_eq!(b.tried(), [old.as_str(), "light", "light"]);
}

#[test]
fn a_model_that_does_not_work_is_not_chosen() {
    let b = bench();
    *lock(&b.model.broken) = Some(ErrorCode::ModelIncompatible);
    let error = b.writer.try_model("new", || panic!("chosen")).unwrap_err();
    assert_eq!(error.code, ErrorCode::ModelIncompatible);
    assert!(!b.queue.text_turn().is_held() && !b.queue.text_turn().is_trying());
}

#[test]
fn no_model_is_tried_during_a_recording() {
    let b = bench();
    b.queue.set_recording(true);
    let mut chosen = false;
    b.writer
        .try_model("new", || {
            chosen = true;
            Ok(())
        })
        .unwrap();
    assert!(chosen && b.tried().is_empty());
}

#[test]
fn a_recording_that_starts_at_any_moment_gets_the_room() {
    let b = bench();
    b.model.endless.store(true, Ordering::SeqCst);
    b.writer.ask(&b.meeting).unwrap();
    for i in 0..60 {
        std::thread::sleep(Duration::from_micros(i * 137));
        b.queue.set_recording(true);
        // Whoever holds it now has been told to give it back.
        let turn = b.queue.text_turn();
        assert!(!turn.is_held() || turn.is_recalled());
        assert!(b.queue.text_room(true).is_none());
        b.wait("the room", || !b.queue.text_turn().is_held());
        b.queue.set_recording(false);
    }
    b.finishes();
}

#[test]
fn all_older_meetings_are_summarised_after_the_newest_one() {
    let b = bench();
    b.change(|s| s.auto_summary = false);
    let others: Vec<_> = (0..3).map(|_| meeting(b.store())).collect();
    assert_eq!(b.writer.backlog().unwrap().missing, 4);
    b.writer.ask_all().unwrap();
    b.finishes();
    b.wait("all of them", || others.iter().all(|id| b.has_summary(id)));
    assert_eq!(b.writer.backlog().unwrap(), SummaryBacklog::default());
}

#[test]
fn giving_up_all_ends_the_present_one_but_not_what_was_asked_for_by_itself() {
    let b = bench();
    let others: Vec<_> = (0..3).map(|_| meeting(b.store())).collect();
    b.model.endless.store(true, Ordering::SeqCst);
    b.writer.ask_all().unwrap();
    b.wait("writing", || b.asked() > 0);
    b.writer.cancel_all().unwrap();
    b.wait("the end", || !b.writer.is_writing());
    let backlog = b.writer.backlog().unwrap();
    assert_eq!((backlog.missing, backlog.waiting), (4, 0));
    assert!(matches!(b.state(), SummaryState::Idle));

    b.writer.ask(&b.meeting).unwrap();
    b.writer.ask_all().unwrap();
    b.wait("writing", || b.asked() > 1);
    b.writer.cancel_all().unwrap();
    b.finishes();
    assert!(!others.iter().any(|id| b.has_summary(id)));
}

#[test]
fn older_meetings_wait_for_a_model_that_cannot_be_loaded() {
    let b = bench();
    let second = meeting(b.store());
    *lock(&b.model.broken) = Some(ErrorCode::InsufficientMemory);
    b.writer.ask_all().unwrap();
    b.wait("several attempts", || b.tried().len() >= 3);
    assert_eq!(b.writer.backlog().unwrap().waiting, 2);
    assert_eq!(lock(&b.notices).len(), 1);
    *lock(&b.model.broken) = None;
    b.finishes();
    b.wait("the other", || b.has_summary(&second));
}

const SPOKEN: &str = "um the train leave on 3 March";
const WRITTEN: &str = "The train leaves on 3 March.";

impl Bench {
    fn fixes_grammar(&self) {
        self.change(|s| {
            s.writing.fix_grammar = true;
            s.writing.rewrite = false;
        });
        *lock(&self.model.says) = WRITTEN.into();
    }

    fn tidy(&self) -> Option<String> {
        let mark = self.writer.tidying_mark();
        self.writer
            .tidy(SPOKEN, &self.store().settings().unwrap().writing, mark)
            .map(|t| t.to_string())
    }

    fn dictate(&self) -> crate::queue::LiveRoom {
        self.queue.reserve_for_dictation(("s".into(), true), false)
    }
}

#[test]
fn dictated_words_are_corrected_only_when_a_person_wants_it() {
    let b = bench();
    b.change(|s| {
        s.writing.fix_grammar = false;
        s.writing.rewrite = false;
    });
    assert_eq!(b.tidy(), None);
    assert!(b.tried().is_empty(), "nothing is loaded for it");
    b.fixes_grammar();
    assert_eq!(b.tidy().as_deref(), Some(WRITTEN));
    *lock(&b.model.says) = "The bus leaves on 4 March.".into();
    assert_eq!(b.tidy(), None, "another number is refused");
}

#[test]
fn the_model_comes_while_a_person_speaks_and_stays_for_the_next_time() {
    let b = bench();
    b.fixes_grammar();
    for _ in 0..2 {
        let room = b.dictate();
        room.clear(&("s".into(), true), &CancelToken::default());
        b.writer.prepare_tidying();
        b.wait("the model", || b.is_loaded());
        drop(room);
        assert_eq!(b.tidy().as_deref(), Some(WRITTEN));
    }
    assert_eq!(b.tried().len(), 1, "loaded once");
    // A meeting still gets all of the memory.
    let room = b.queue.reserve_for_live();
    room.clear(&("s".into(), true), &CancelToken::default());
    assert!(!b.is_loaded());
}

#[test]
fn no_summary_is_written_while_a_person_dictates() {
    let b = bench();
    b.fixes_grammar();
    let room = b.dictate();
    b.writer.prepare_tidying();
    b.wait("the model", || b.is_loaded());
    lock(&b.model.says).clear();
    b.writer.ask(&b.meeting).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(b.asked(), 0);
    drop(room);
    b.finishes();
}

#[test]
fn a_text_model_that_is_too_large_comes_after_the_dictation() {
    let b = bench();
    b.fixes_grammar();
    b.model.memory.store(u64::MAX / 4, Ordering::SeqCst);
    let room = b.dictate();
    b.writer.prepare_tidying();
    std::thread::sleep(Duration::from_millis(100));
    assert!(!b.is_loaded());
    drop(room);
    assert_eq!(b.tidy().as_deref(), Some(WRITTEN));
}

#[test]
fn giving_up_a_dictation_ends_its_correction_at_once() {
    let b = bench();
    b.fixes_grammar();
    b.model.endless.store(true, Ordering::SeqCst);
    std::thread::scope(|scope| {
        let began = Instant::now();
        let tidied = scope.spawn(|| b.tidy());
        b.wait("the model", || b.asked() > 0);
        b.writer.cancel_tidying();
        assert_eq!(tidied.join().unwrap(), None);
        assert!(began.elapsed() < Duration::from_secs(3));
    });
    // Also when it was given up just before.
    let mark = b.writer.tidying_mark();
    b.writer.cancel_tidying();
    assert!(b
        .writer
        .tidy(SPOKEN, &WritingSettings::default(), mark)
        .is_none());
}

#[test]
fn words_are_kept_when_the_model_cannot_be_loaded_or_takes_too_long() {
    let b = bench();
    b.fixes_grammar();
    *lock(&b.model.broken) = Some(ErrorCode::InsufficientMemory);
    assert_eq!(b.tidy(), None);
    *lock(&b.model.broken) = None;
    b.model.endless.store(true, Ordering::SeqCst);
    let began = Instant::now();
    assert_eq!(b.tidy(), None);
    assert!(began.elapsed() < Duration::from_secs(8));
    b.model.endless.store(false, Ordering::SeqCst);
    assert_eq!(b.tidy().as_deref(), Some(WRITTEN), "it works again");
}

#[test]
fn a_selected_text_is_changed_by_what_was_said_or_stays() {
    let b = bench();
    b.fixes_grammar();
    let change = || {
        let mark = b.writer.tidying_mark();
        b.writer.change(SPOKEN, "make it polite", mark)
    };
    *lock(&b.model.says) = "The train is leaving on 3 March.".into();
    assert_eq!(&**change().unwrap(), "The train is leaving on 3 March.");
    // An invented number.
    *lock(&b.model.says) = "The train leaves on 4 March.".into();
    assert_eq!(change().unwrap_err().code, ErrorCode::InvalidInput);
    // Given up before the model was asked.
    let mark = b.writer.tidying_mark();
    b.writer.cancel_tidying();
    let asked = b.asked();
    let given_up = b.writer.change(SPOKEN, "make it polite", mark);
    assert_eq!(given_up.unwrap_err().code, ErrorCode::Cancelled);
    assert_eq!(b.asked(), asked);
}

#[test]
fn a_card_gets_a_new_version_or_the_reason_why_not() {
    let b = bench();
    let ask = RewriteRequest {
        action: RewriteAction::Rephrase,
        instruction: String::new(),
        language: String::new(),
    };
    let revise = || {
        let mark = b.writer.tidying_mark();
        b.writer.revise(SPOKEN, &ask, mark)
    };
    assert!(matches!(b.writer.reviser(), Ok(RewriteModel::Local { .. })));
    *lock(&b.model.says) = "The train departs on 3 March.".into();
    assert_eq!(&**revise().unwrap(), "The train departs on 3 March.");
    // Nothing to change is no failure.
    *lock(&b.model.says) = SPOKEN.into();
    assert_eq!(&**revise().unwrap(), SPOKEN);
    // An invented number.
    *lock(&b.model.says) = "The train departs on 4 March.".into();
    assert_eq!(revise().unwrap_err().code, ErrorCode::InvalidInput);
    // The card was closed before the model was asked.
    let mark = b.writer.tidying_mark();
    b.writer.cancel_tidying();
    let asked = b.asked();
    let closed = b.writer.revise(SPOKEN, &ask, mark);
    assert_eq!(closed.unwrap_err().code, ErrorCode::Cancelled);
    assert_eq!(b.asked(), asked);
}
