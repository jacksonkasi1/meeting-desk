use super::*;
use md_store::{MemorySecretStore, NewMeeting, NewSegment};
use std::sync::atomic::AtomicBool;

#[derive(Default)]
struct Model {
    loaded: AtomicBool,
    asked: AtomicU64,
    endless: AtomicBool,
    /// Loading fails with this.
    broken: Mutex<Option<ErrorCode>>,
    /// Every model that was loaded or could not be.
    tried: Mutex<Vec<String>>,
}

struct Fake(Arc<Model>, ModelDescriptor);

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
        self.0.loaded.store(false, Ordering::SeqCst);
    }
}

impl TextProvider for Fake {
    fn context_tokens(&self) -> u32 {
        8192
    }
    fn count_tokens(&mut self, text: &str, _: &CancelToken) -> Result<u32> {
        if !self.0.loaded.load(Ordering::SeqCst) {
            lock(&self.0.tried).push(self.1.id.clone());
            if let Some(code) = *lock(&self.0.broken) {
                return Err(AppError::new(code, "It could not be loaded."));
            }
        }
        self.0.loaded.store(true, Ordering::SeqCst);
        Ok(text.len() as u32 / 4)
    }
    fn generate(&mut self, _: &Prompt, cancel: &CancelToken) -> Result<String> {
        self.0.asked.fetch_add(1, Ordering::SeqCst);
        while self.0.endless.load(Ordering::SeqCst) {
            cancel.check()?;
            std::thread::sleep(Duration::from_millis(2));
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
            ..descriptor.unwrap()
        };
        Ok(Box::new(Fake(self.0.clone(), descriptor)))
    }
}

struct Bench {
    model: Arc<Model>,
    queue: Queue,
    writer: Writer,
    meeting: String,
    notices: Arc<Mutex<Vec<AppError>>>,
    secrets: Arc<MemorySecretStore>,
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
    let events: Events = Arc::new(move |e| {
        if let Event::Notice(n) = e {
            lock(&seen).push(n);
        }
    });
    let queue = Queue::new(store.clone(), providers.clone(), events.clone());
    let mut writer = Writer::new(store, providers, events, queue.clone());
    Arc::get_mut(&mut writer.0).unwrap().first_delay = first_delay;
    queue.spawn();
    writer.spawn();
    Bench {
        model,
        queue,
        writer,
        meeting,
        notices,
        secrets,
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
    let error = b.writer.plan("sort").unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidState);

    b.queue.set_recording(false);
    b.finishes();
}

#[test]
fn live_words_begin_once_the_model_has_left() {
    let b = bench();
    b.write_endlessly();
    let room = b.queue.reserve_for_live();
    room.clear(&CancelToken::default());
    assert!(!b.is_loaded());
    assert!(matches!(b.state(), SummaryState::Waiting));
    drop(room);
    b.finishes();
}

#[test]
fn a_recording_ends_the_wait_for_a_plan() {
    let b = bench();
    b.model.endless.store(true, Ordering::SeqCst);
    let writer = b.writer.clone();
    let plan = std::thread::spawn(move || writer.plan("sort"));
    b.wait("the question", || b.asked() > 0);
    b.queue.set_recording(true);
    let error = plan.join().unwrap().unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidState);
    assert!(!b.writer.is_writing());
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
        assert!(b.queue.text_room().is_none());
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
