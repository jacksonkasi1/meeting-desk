//! The index for searching by meaning beside everything else that needs the
//! memory.

use super::*;

/// The model that reads. Every text means the same to it.
#[derive(Default)]
pub struct Reader {
    installed: AtomicBool,
    loaded: AtomicBool,
    loads: AtomicU64,
    /// Texts in each batch it was asked for.
    batches: Mutex<Vec<usize>>,
    questions: AtomicU64,
    endless: AtomicBool,
    broken: Mutex<Option<ErrorCode>>,
    memory: AtomicU64,
}

struct Reading(Arc<Reader>, ModelDescriptor, bool);

impl Reader {
    pub fn model(
        self: &Arc<Self>,
        id: &str,
        like: &ModelDescriptor,
    ) -> Result<Box<dyn MeaningProvider>> {
        if !self.installed.load(Ordering::SeqCst) {
            return Err(AppError::new(ErrorCode::ModelMissing, "Not installed."));
        }
        let descriptor = ModelDescriptor {
            id: id.into(),
            memory_bytes: self.memory.load(Ordering::SeqCst),
            ..like.clone()
        };
        Ok(Box::new(Reading(self.clone(), descriptor, false)))
    }
}

impl ModelProvider for Reading {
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

impl Drop for Reading {
    fn drop(&mut self) {
        if self.2 {
            self.0.loaded.store(false, Ordering::SeqCst);
        }
    }
}

impl MeaningProvider for Reading {
    fn meanings(
        &mut self,
        texts: &[String],
        of: MeaningOf,
        cancel: &CancelToken,
    ) -> Result<Vec<Vec<f32>>> {
        if !std::mem::replace(&mut self.2, true) {
            self.0.loads.fetch_add(1, Ordering::SeqCst);
            self.0.loaded.store(true, Ordering::SeqCst);
        }
        match of {
            MeaningOf::Passage => lock(&self.0.batches).push(texts.len()),
            MeaningOf::Question => {
                self.0.questions.fetch_add(1, Ordering::SeqCst);
            }
        }
        if let Some(code) = *lock(&self.0.broken) {
            return Err(AppError::new(code, "It does not work."));
        }
        while self.0.endless.load(Ordering::SeqCst) {
            cancel.check()?;
            std::thread::sleep(Duration::from_millis(2));
        }
        let mut vector = vec![0.0; MEANING_SIZE];
        vector[0] = 1.0;
        Ok(vec![vector; texts.len()])
    }
}

fn with_reader(b: Bench) -> Bench {
    b.reader().installed.store(true, Ordering::SeqCst);
    b.queue.wake();
    b
}

impl Bench {
    fn reader(&self) -> &Reader {
        &self.model.reader
    }

    fn index(&self) -> SearchIndex {
        self.writer.search_index().unwrap()
    }

    fn is_ready(&self) {
        self.wait("the index", || {
            self.index().state == SearchIndexState::Ready
        });
    }

    fn batches(&self) -> usize {
        lock(&self.reader().batches).len()
    }

    fn reads_endlessly(&self) {
        self.reader().endless.store(true, Ordering::SeqCst);
        self.reader().installed.store(true, Ordering::SeqCst);
        self.queue.wake();
        self.wait("a batch", || self.batches() > 0);
    }

    fn reads_on(&self) {
        self.reader().endless.store(false, Ordering::SeqCst);
        self.queue.wake();
        self.is_ready();
    }

    fn asks(&self) -> AssistantMessage {
        let id = self.question("Who starts, as we discussed?").info.id;
        self.wait("the answer", || {
            matches!(
                self.answer(&id).state,
                MessageState::Done | MessageState::Failed { .. }
            )
        });
        self.answer(&id)
    }
}

fn long_meeting(store: &Store) -> String {
    let id = meeting(store);
    let said: Vec<NewSegment> = (0..12)
        .map(|i| NewSegment {
            track_index: 0,
            start_ms: i * 1000,
            end_ms: i * 1000 + 900,
            speaker: None,
            text: format!("Part {i}. {}", "We start in May. ".repeat(70)),
            language: None,
            review: vec![],
        })
        .collect();
    store
        .replace_transcript(&id, &[], &said, &UsedModels::default())
        .unwrap();
    id
}

#[test]
fn meetings_are_read_in_small_batches_and_only_once() {
    let b = bench();
    long_meeting(b.store());
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(b.index().state, SearchIndexState::NoModel);
    assert!(lock(&b.notices).is_empty(), "quietly");
    let b = with_reader(b);
    b.is_ready();
    assert_eq!(*lock(&b.reader().batches), [8, 4, 1], "the newest first");
    let index = b.index();
    assert_eq!((index.indexed, index.meetings), (2, 2));
    assert!(index.bytes > 0);
    assert!(b.tried().is_empty(), "the text model is not needed");
    let news = b.index_news.load(Ordering::SeqCst);
    assert!((1..=2).contains(&news), "{news} for three batches");
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(b.batches(), 3);

    b.store().rename_meeting(&b.meeting, "Other").unwrap();
    b.queue.wake();
    b.is_ready();
    assert_eq!(b.batches(), 3, "a title alone changes no words");
    b.change(|s| s.idle_unload_seconds = 0);
    b.wait("the model to leave", || {
        !b.reader().loaded.load(Ordering::SeqCst)
    });
    assert_eq!(b.reader().loads.load(Ordering::SeqCst), 1);
}

#[test]
fn a_recording_and_live_words_come_first() {
    let b = bench();
    b.reads_endlessly();
    b.queue.set_recording(true);
    b.wait("the model to leave", || {
        !b.reader().loaded.load(Ordering::SeqCst)
    });
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(b.batches(), 1, "nothing during a recording");
    assert_eq!(b.index().state, SearchIndexState::Building);
    b.queue.set_recording(false);
    b.wait("another try", || b.batches() == 2);

    let room = b.queue.reserve_for_live();
    room.clear(&("s".into(), true), &CancelToken::default());
    assert!(!b.reader().loaded.load(Ordering::SeqCst));
    drop(room);
    b.reads_on();
}

#[test]
fn a_dictation_gets_the_memory_at_once() {
    let b = bench();
    b.reads_endlessly();
    let room = b.dictate();
    room.clear(&("s".into(), true), &CancelToken::default());
    assert!(!b.reader().loaded.load(Ordering::SeqCst));
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(b.batches(), 1);
    drop(room);
    b.reads_on();
}

#[test]
fn a_question_and_a_summary_interrupt_it() {
    let b = bench();
    b.reads_endlessly();
    // Nothing is read yet, so the question is searched by words alone.
    assert_eq!(b.asks().state, MessageState::Done);
    assert_eq!(b.reader().questions.load(Ordering::SeqCst), 0);
    b.wait("the next batch", || b.batches() > 1);
    b.writer.ask(&b.meeting).unwrap();
    b.finishes();
    b.reads_on();
}

#[test]
fn a_question_is_searched_by_meaning_beside_the_text_model() {
    let b = with_reader(bench());
    // Too much for one piece of material, so that something is looked for.
    for _ in 0..4 {
        long_meeting(b.store());
    }
    b.queue.wake();
    b.is_ready();
    assert_eq!(b.asks().state, MessageState::Done);
    assert_eq!(b.reader().questions.load(Ordering::SeqCst), 1);
    assert!(b.is_loaded() && b.reader().loaded.load(Ordering::SeqCst));

    // The setting counts at once.
    b.change(|s| s.search_by_meaning = false);
    assert_eq!(b.asks().state, MessageState::Done);
    assert_eq!(b.reader().questions.load(Ordering::SeqCst), 1);
    assert_eq!(b.index().state, SearchIndexState::Off);
    assert!(b.index().bytes > 0, "kept for the next time");
}

#[test]
fn no_trouble_with_the_search_model_reaches_a_question() {
    let b = with_reader(bench_with(Duration::from_secs(60)));
    long_meeting(b.store());
    b.queue.wake();
    b.is_ready();
    let asked = || b.reader().questions.load(Ordering::SeqCst);

    // Too large for this Mac.
    b.reader().memory.store(u64::MAX / 4, Ordering::SeqCst);
    b.writer.settings_changed();
    b.change(|s| s.idle_unload_seconds = 0);
    b.wait("the model to leave", || {
        !b.reader().loaded.load(Ordering::SeqCst)
    });
    assert_eq!(b.asks().state, MessageState::Done);
    assert_eq!(asked(), 0);

    b.reader().memory.store(0, Ordering::SeqCst);
    *lock(&b.reader().broken) = Some(ErrorCode::WorkerCrashed);
    assert_eq!(b.asks().state, MessageState::Done);
    assert_eq!(asked(), 1);
    // It is not tried again with each question.
    assert_eq!(b.asks().state, MessageState::Done);
    assert_eq!(asked(), 1);
    assert!(lock(&b.notices).is_empty());
}

#[test]
fn a_question_does_not_wait_for_a_slow_search_model() {
    let b = with_reader(bench());
    b.is_ready();
    long_meeting(b.store());
    b.reads_endlessly();
    let start = Instant::now();
    assert_eq!(b.asks().state, MessageState::Done);
    assert!(start.elapsed() < Duration::from_secs(9));
    assert_eq!(b.reader().questions.load(Ordering::SeqCst), 1);
}

#[test]
fn a_model_that_fails_is_tried_again_after_a_pause() {
    let b = bench_with(Duration::from_millis(300));
    *lock(&b.reader().broken) = Some(ErrorCode::Internal);
    let b = with_reader(b);
    b.wait("the first try", || b.batches() == 1);
    std::thread::sleep(Duration::from_millis(150));
    assert_eq!(b.batches(), 1, "no loop");
    *lock(&b.reader().broken) = None;
    b.is_ready();
    assert!(lock(&b.notices).is_empty());
}

#[test]
fn a_cleaned_index_stays_empty_while_it_is_being_built() {
    let b = bench();
    b.reads_endlessly();
    b.writer.clear_search_index().unwrap();
    b.reader().endless.store(false, Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(100));
    let index = b.index();
    assert_eq!((index.bytes, index.indexed), (0, 0));
    assert_eq!(index.state, SearchIndexState::Off);
    assert_eq!(b.batches(), 1);

    b.change(|s| s.search_by_meaning = true);
    b.writer.settings_changed();
    b.is_ready();
}

#[test]
fn an_edit_and_a_restored_meeting_are_read_again() {
    let b = with_reader(bench());
    b.is_ready();
    let segment = b.store().transcript(&b.meeting).unwrap().segments[0]
        .id
        .clone();
    b.store()
        .edit_segment(&segment, "We start in June.")
        .unwrap();
    assert_eq!(b.index().state, SearchIndexState::Building);
    b.queue.wake();
    b.is_ready();
    assert_eq!(b.batches(), 2);

    b.store().trash_meeting(&b.meeting).unwrap();
    assert_eq!(b.index().meetings, 0);
    b.store().restore_meeting(&b.meeting).unwrap();
    b.is_ready();
    assert_eq!(b.batches(), 2, "nothing was lost in the Trash");
}
