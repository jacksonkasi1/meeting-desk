//! Dictation with a fake microphone and fake models. Each level of loudness is
//! a word: 5000 is "w5".

#[allow(dead_code)]
#[path = "../../tests/support/mod.rs"]
mod support;

use super::*;
use crate::live::{Choice, Live};
use crate::{Engine, Event};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use support::{descriptor, Bench, FakeProviders};

const MARKER: &str = "zebrafinch";

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// All speech models in memory. Handles of one model share it.
#[derive(Default)]
struct Memory {
    users: Mutex<HashMap<String, usize>>,
    loads: Mutex<Vec<String>>,
    /// Two different ones were in memory together.
    together: AtomicBool,
    /// Loading waits for this to be false.
    stuck: AtomicBool,
    /// It answers this slowly.
    delay_ms: AtomicUsize,
    /// The next answers fail.
    broken: AtomicBool,
    read: AtomicUsize,
    /// Milliseconds of each stretch that was read in full.
    finals: Mutex<Vec<usize>>,
    languages: Mutex<Vec<Option<String>>>,
    /// The names of the last reading.
    hints: Mutex<Vec<String>>,
    installed: Mutex<Vec<ModelDescriptor>>,
    /// The one unfinished line of a model that follows speech.
    follows: AtomicBool,
    line: Mutex<Option<Vec<i16>>>,
    /// It is a service: it hears each sound once, and keeps what it heard.
    hears_once: AtomicBool,
    heard: Mutex<Vec<i16>>,
    forgotten: AtomicUsize,
    /// Speech detection answers this slowly, once.
    vad_ms: AtomicUsize,
    /// It takes a short first sound for speech only until more has come.
    drops_click: AtomicBool,
}

/// Speech detection whose answer for the same sound may change.
struct Vad(Box<dyn VoiceActivityProvider>, Arc<Memory>);

impl ModelProvider for Vad {
    fn descriptor(&self) -> &ModelDescriptor {
        self.0.descriptor()
    }
    fn load(&mut self) -> Result<()> {
        self.0.load()
    }
    fn unload(&mut self) {
        self.0.unload();
    }
    fn health(&self) -> Health {
        self.0.health()
    }
}

impl VoiceActivityProvider for Vad {
    fn detect(&mut self, pcm: &[i16], cancel: &CancelToken) -> Result<Vec<Span>> {
        let slow = self.1.vad_ms.swap(0, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(slow as u64));
        let mut spans = self.0.detect(pcm, cancel)?;
        let click = spans.first().is_some_and(|s| s.end_ms - s.start_ms < 150);
        if self.1.drops_click.load(Ordering::SeqCst) && click && pcm.len() > 1500 * 16 {
            spans.remove(0);
        }
        Ok(spans)
    }
}

struct Speech(Arc<Memory>, ModelDescriptor, bool);

impl Speech {
    fn hold(&mut self) {
        if std::mem::replace(&mut self.2, true) {
            return;
        }
        let mut users = lock(&self.0.users);
        let count = users.entry(self.1.id.clone()).or_default();
        *count += 1;
        if *count == 1 {
            lock(&self.0.loads).push(self.1.id.clone());
        }
        if users.values().filter(|n| **n > 0).count() > 1 {
            self.0.together.store(true, Ordering::SeqCst);
        }
    }
}

impl ModelProvider for Speech {
    fn descriptor(&self) -> &ModelDescriptor {
        &self.1
    }
    fn load(&mut self) -> Result<()> {
        self.hold();
        Ok(())
    }
    fn unload(&mut self) {
        if std::mem::take(&mut self.2) {
            *lock(&self.0.users).get_mut(&self.1.id).unwrap() -= 1;
        }
    }
    fn health(&self) -> Health {
        Health::Loaded
    }
}

impl Drop for Speech {
    fn drop(&mut self) {
        self.unload();
    }
}

impl SpeechToTextProvider for Speech {
    fn transcribe(
        &mut self,
        pcm: &[i16],
        options: &TranscribeOptions,
        cancel: &CancelToken,
    ) -> Result<Vec<SpeechSegment>> {
        self.hold();
        while self.0.stuck.load(Ordering::SeqCst) {
            cancel.check()?;
            std::thread::sleep(Duration::from_millis(2));
        }
        std::thread::sleep(Duration::from_millis(
            self.0.delay_ms.load(Ordering::SeqCst) as u64,
        ));
        cancel.check()?;
        let line = lock(&self.0.line).take();
        if self.0.hears_once.load(Ordering::SeqCst) {
            // Like a call: what it was given of this line is not sent again.
            let given = line.map_or(0, |line| line.len()).min(pcm.len());
            lock(&self.0.heard).extend_from_slice(&pcm[given..]);
        }
        let mut words: Vec<(i16, i64, i64)> = vec![];
        for (i, frame) in pcm.chunks(1600).enumerate() {
            let level = frame.iter().map(|s| s.abs()).max().unwrap_or(0) / 1000;
            let at = i as i64 * 100;
            match words.last_mut() {
                _ if level == 0 => {}
                Some(w) if w.0 == level && w.2 == at => w.2 += 100,
                _ => words.push((level, at, at + 100)),
            }
        }
        if words.is_empty() {
            return Ok(vec![]);
        }
        if self.0.broken.load(Ordering::SeqCst) {
            return Err(AppError::new(ErrorCode::WorkerCrashed, "It stopped."));
        }
        self.0.read.fetch_add(1, Ordering::SeqCst);
        lock(&self.0.languages).push(options.language.clone());
        *lock(&self.0.hints) = options.hints.clone();
        if !options.draft {
            lock(&self.0.finals).push(pcm.len() / 16);
        }
        let said = words.into_iter().map(|(level, start_ms, end_ms)| {
            let (text, sure) = match level {
                30 => (MARKER.to_owned(), 0.9),
                // Invented for a noise.
                1 => ("Thank you for watching.".to_owned(), 0.1),
                n => (format!("w{n}"), 0.9),
            };
            SpeechSegment {
                start_ms,
                end_ms,
                text,
                language: options.language.clone().or(Some("en".into())),
                words: vec![],
                no_speech_probability: 1.0 - sure,
                confidence: sure,
            }
        });
        Ok(said.collect())
    }

    fn listen(
        &mut self,
        pcm: &[i16],
        _: &TranscribeOptions,
        new_line: bool,
        _: &CancelToken,
    ) -> Result<Option<String>> {
        self.hold();
        if !self.0.follows.load(Ordering::SeqCst) {
            return Ok(None);
        }
        if self.0.hears_once.load(Ordering::SeqCst) {
            while self.0.stuck.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(2));
            }
            lock(&self.0.heard).extend_from_slice(pcm);
        }
        let mut line = lock(&self.0.line);
        if new_line {
            *line = None;
        }
        let line = line.get_or_insert_default();
        line.extend_from_slice(pcm);
        let first = line.iter().find(|s| **s >= 1000).map_or(0, |s| s / 1000);
        Ok(Some(format!("follows from w{first}")))
    }

    fn forget_words(&mut self) {
        self.0.forgotten.fetch_add(1, Ordering::SeqCst);
    }

    fn may_repeat(&self) -> bool {
        !self.0.hears_once.load(Ordering::SeqCst)
    }

    fn detect_language(
        &mut self,
        pcm: &[i16],
        _: &[String],
        _: &CancelToken,
    ) -> Result<Option<(String, f32)>> {
        let loud = pcm.iter().max().copied().unwrap_or(0);
        let language = if loud >= 10_000 { "ta" } else { "en" };
        Ok(Some((language.into(), 0.95)))
    }
}

struct Models(FakeProviders, Arc<Memory>);

impl Providers for Models {
    fn speech(&self, id: &str, _: bool) -> Result<Box<dyn SpeechToTextProvider>> {
        if id == "missing" {
            return Err(AppError::new(ErrorCode::ModelMissing, "Not installed."));
        }
        let descriptor = descriptor(id, ModelPurpose::SpeechToText);
        Ok(Box::new(Speech(self.1.clone(), descriptor, false)))
    }
    fn diarizer(&self, id: &str) -> Result<Box<dyn SpeakerDiarizationProvider>> {
        self.0.diarizer(id)
    }
    fn embedder(&self, id: &str) -> Result<Box<dyn SpeakerEmbeddingProvider>> {
        self.0.embedder(id)
    }
    fn vad(&self) -> Result<Box<dyn VoiceActivityProvider>> {
        Ok(Box::new(Vad(self.0.vad()?, self.1.clone())))
    }
    fn installed_speech(&self) -> Vec<ModelDescriptor> {
        lock(&self.1.installed).clone()
    }
}

#[derive(Default)]
struct FakeMicrophone {
    ear: Mutex<Option<Box<dyn BlockWriter>>>,
    opened: AtomicUsize,
    error: Mutex<Option<AppError>>,
}

struct Opened(Arc<FakeMicrophone>);

impl Drop for Opened {
    fn drop(&mut self) {
        lock(&self.0.ear).take();
    }
}

struct Desk {
    engine: Engine,
    providers: Arc<Models>,
    memory: Arc<Memory>,
    microphone: Arc<FakeMicrophone>,
    dictations: Dictations,
    told: Arc<Mutex<Vec<DictationEvent>>>,
    meeting: Arc<Mutex<Vec<LiveTranscript>>>,
    events: Events,
    at_ms: Mutex<i64>,
    bench: Bench,
}

struct Meeting {
    live: Live,
    ear: Box<dyn BlockWriter>,
    at_ms: i64,
}

impl Meeting {
    fn hear(&mut self, ms: i64, level: i16) {
        for _ in 0..ms / 100 {
            self.ear.preview(self.at_ms * 1000, &[level; 1600]);
            self.at_ms += 100;
        }
    }
}

fn wait(what: &str, done: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(45);
    while !done() {
        assert!(Instant::now() < end, "timed out: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

impl Desk {
    fn new() -> Self {
        let bench = Bench::new();
        let memory: Arc<Memory> = Arc::default();
        let fakes = FakeProviders(bench.fakes.clone());
        let providers = Arc::new(Models(fakes, memory.clone()));
        let engine = bench.start_with(bench.store(), providers.clone(), |_| {});
        let told: Arc<Mutex<Vec<DictationEvent>>> = Arc::default();
        let meeting: Arc<Mutex<Vec<LiveTranscript>>> = Arc::default();
        let events: Events = {
            let (told, meeting) = (told.clone(), meeting.clone());
            Arc::new(move |e| match e {
                Event::Dictation(e) => lock(&told).push(e),
                Event::Live(t) => lock(&meeting).push(t),
                _ => {}
            })
        };
        let microphone: Arc<FakeMicrophone> = Arc::default();
        let open: Open = {
            let microphone = microphone.clone();
            Arc::new(move |_, ear| {
                microphone.opened.fetch_add(1, Ordering::SeqCst);
                if let Some(e) = lock(&microphone.error).clone() {
                    return Err(e);
                }
                *lock(&microphone.ear) = Some(ear);
                Ok(Box::new(Opened(microphone.clone())))
            })
        };
        let dictations = Dictations::with_microphone(
            engine.store.clone(),
            providers.clone(),
            events.clone(),
            engine.queue.clone(),
            open,
        );
        let desk = Self {
            engine,
            providers,
            memory,
            microphone,
            dictations,
            told,
            meeting,
            events,
            at_ms: Mutex::default(),
            bench,
        };
        desk.settings(|s| s.speech_model = "a".into());
        desk
    }

    fn settings(&self, change: impl FnOnce(&mut Settings)) {
        let mut settings = self.engine.store.settings().unwrap();
        change(&mut settings);
        self.engine.store.save_settings(&settings).unwrap();
    }

    fn start(&self) {
        self.dictations.start(true).unwrap();
        wait("the microphone", || self.is_open());
    }

    fn is_open(&self) -> bool {
        lock(&self.microphone.ear).is_some()
    }

    /// False once the microphone has been closed.
    fn hear(&self, ms: i64, level: i16) -> bool {
        let mut at = lock(&self.at_ms);
        for _ in 0..ms / 100 {
            let mut ear = lock(&self.microphone.ear);
            let Some(ear) = ear.as_mut() else {
                return false;
            };
            ear.preview(*at * 1000, &[level; 1600]);
            *at += 100;
        }
        true
    }

    fn finish(&self) -> String {
        self.dictations.finish().unwrap().to_string()
    }

    fn was_told(&self, wanted: impl Fn(&DictationEvent) -> bool) -> bool {
        lock(&self.told).iter().any(wanted)
    }

    fn shows(&self, words: &str) -> bool {
        self.was_told(|e| match e {
            DictationEvent::Words { settled, partial } => {
                format!("{} {}", **settled, **partial).contains(words)
            }
            _ => false,
        })
    }

    fn has_ended(&self) -> bool {
        self.was_told(|e| matches!(e, DictationEvent::Ended(_)))
    }

    fn in_memory(&self) -> Vec<String> {
        let users = lock(&self.memory.users);
        let mut found: Vec<_> = users.iter().filter(|u| *u.1 > 0).collect();
        found.sort();
        found.into_iter().map(|u| u.0.clone()).collect()
    }

    fn loads(&self) -> Vec<String> {
        lock(&self.memory.loads).clone()
    }

    /// As `Engine::start_recording` does, without a microphone.
    fn meeting(&self, language: Option<&str>) -> Meeting {
        self.engine.queue.set_recording(true);
        let room = self.engine.queue.reserve_for_live();
        let (live, mut ears) = Live::start(
            "m",
            language.map(str::to_owned),
            vec![(Side::Room, Box::new(Nowhere))],
            self.providers.clone(),
            self.engine.store.settings().unwrap(),
            self.events.clone(),
            room,
        );
        Meeting {
            live,
            ear: ears.remove(0),
            at_ms: 0,
        }
    }

    fn end(&self, meeting: Meeting) -> LiveTranscript {
        let text = meeting.live.stop();
        self.engine.queue.set_recording(false);
        text
    }
}

struct Nowhere;

impl BlockWriter for Nowhere {
    fn write(&mut self, _: PcmBlock) -> Result<()> {
        Ok(())
    }
}

fn settled(meeting: &Meeting) -> Vec<String> {
    let lines = meeting.live.text().lines.into_iter();
    lines.filter(|l| l.settled).map(|l| l.text).collect()
}

#[test]
fn words_appear_while_speaking_and_the_last_line_is_read_once_more() {
    let desk = Desk::new();
    desk.start();
    assert!(desk.dictations.is_running());
    desk.hear(2000, 5000);
    wait("a draft", || desk.shows(" w5"));
    desk.hear(1000, 0);
    wait("a line", || desk.shows("w5 "));
    desk.hear(2000, 6000);
    wait("the next draft", || desk.shows("w5 w6"));
    lock(&desk.memory.finals).clear();
    assert_eq!(desk.finish(), "w5 w6");
    assert!(!desk.is_open() && !desk.dictations.is_running());
    assert_eq!(lock(&desk.memory.finals).len(), 1, "only the open line");
    let told = lock(&desk.told);
    let at = |f: fn(&DictationEvent) -> bool| told.iter().position(f).unwrap();
    assert!(
        at(|e| matches!(e, DictationEvent::Hearing))
            < at(|e| matches!(e, DictationEvent::Words { .. }))
    );
    assert!(!told.iter().any(|e| matches!(e, DictationEvent::Ended(_))));
}

#[test]
fn the_first_words_wait_in_memory_while_a_model_loads() {
    let desk = Desk::new();
    desk.memory.stuck.store(true, Ordering::SeqCst);
    desk.start();
    desk.hear(1000, 5000);
    wait("hearing", || {
        desk.was_told(|e| matches!(e, DictationEvent::Hearing))
    });
    assert!(!desk.was_told(|e| matches!(e, DictationEvent::ModelReady)));
    desk.hear(1000, 0);
    desk.hear(1000, 6000);
    desk.hear(1000, 0);
    desk.hear(300, 7000);
    let dictations = desk.dictations.clone();
    let finishing = std::thread::spawn(move || dictations.finish().unwrap().to_string());
    wait("the microphone to close", || !desk.is_open());
    desk.memory.stuck.store(false, Ordering::SeqCst);
    assert_eq!(finishing.join().unwrap(), "w5 w6 w7");
}

/// The call connects while the microphone opens.
#[test]
fn a_service_and_the_microphone_begin_together() {
    let desk = Desk::new();
    desk.settings(|s| {
        s.online.connected.push(OnlineApp::Codex);
        s.online.voice = Some(VoiceService::Codex);
    });
    desk.start();
    desk.hear(1000, 5000);
    desk.hear(1000, 0);
    wait("a line", || desk.shows("w5 "));
    assert_eq!(desk.finish(), "w5");

    let refused = AppError::new(ErrorCode::PermissionDenied, "Not allowed.");
    *lock(&desk.microphone.error) = Some(refused.clone());
    desk.dictations.start(true).unwrap();
    wait("the reason", || {
        desk.was_told(|e| *e == DictationEvent::Ended(Some(refused.clone())))
    });
}

fn service(desk: &Desk) {
    desk.settings(|s| {
        s.online.connected.push(OnlineApp::Codex);
        s.online.voice = Some(VoiceService::Codex);
    });
    desk.memory.follows.store(true, Ordering::SeqCst);
    desk.memory.hears_once.store(true, Ordering::SeqCst);
}

/// The key is pressed right after the last word, whose sound is then given
/// with the whole line. Where the line begins is searched again by then.
#[test]
fn a_service_hears_the_last_sound_of_a_line_that_seems_to_begin_later() {
    let desk = Desk::new();
    service(&desk);
    desk.memory.drops_click.store(true, Ordering::SeqCst);
    desk.start();
    desk.hear(100, 2000);
    desk.hear(400, 0);
    wait("a followed line", || desk.shows("follows from w2"));
    desk.hear(1500, 5000);
    // It is busy while the last word is said and the key is pressed.
    desk.memory.stuck.store(true, Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(200));
    desk.hear(300, 7000);
    let dictations = desk.dictations.clone();
    let finishing = std::thread::spawn(move || dictations.finish());
    wait("the microphone to close", || !desk.is_open());
    desk.memory.stuck.store(false, Ordering::SeqCst);
    finishing.join().unwrap().unwrap();
    let heard = lock(&desk.memory.heard);
    let last = heard.iter().filter(|s| **s == 7000).count();
    assert_eq!(last, 300 * 16, "all of it, once");
    assert_eq!(heard.iter().filter(|s| **s == 5000).count(), 1500 * 16);
}

#[test]
fn a_service_connects_while_speech_detection_loads() {
    let desk = Desk::new();
    service(&desk);
    desk.memory.delay_ms.store(600, Ordering::SeqCst);
    desk.memory.vad_ms.store(600, Ordering::SeqCst);
    let began = Instant::now();
    desk.start();
    wait("the service", || {
        desk.was_told(|e| *e == DictationEvent::ModelReady)
    });
    let took = began.elapsed();
    assert!(
        took < Duration::from_millis(1000),
        "one after the other: {took:?}"
    );
    desk.memory.delay_ms.store(0, Ordering::SeqCst);
    desk.dictations.cancel();
}

#[test]
fn a_cancelled_dictation_sends_a_service_nothing_more() {
    let desk = Desk::new();
    desk.start();
    desk.hear(1000, 5000);
    let forgotten = || desk.memory.forgotten.load(Ordering::SeqCst);
    wait("the words of the one before to be forgotten", || {
        forgotten() == 1
    });
    desk.dictations.cancel();
    wait("what still waits to be forgotten", || forgotten() == 2);
}

/// What a person waits for without a text model: the last word is let end, and
/// nothing else.
#[test]
fn nothing_is_waited_for_after_the_last_word() {
    let desk = Desk::new();
    desk.start();
    desk.hear(1000, 5000);
    desk.hear(1000, 0);
    wait("a line", || desk.shows("w5 "));
    let began = Instant::now();
    let heard = desk.finish();
    let text = prepared(&heard, &Settings::default()).finished(None);
    assert_eq!(&**text.text, "w5");
    let took = began.elapsed();
    assert!(took >= TAIL && took < TAIL + LISTEN_EVERY * 4, "{took:?}");
}

#[test]
fn listening_is_told_at_the_first_real_sound() {
    let desk = Desk::new();
    desk.start();
    let hearing = || desk.was_told(|e| matches!(e, DictationEvent::Hearing));
    desk.hear(300, 0);
    assert!(!hearing());
    desk.hear(100, 40);
    assert!(hearing());
    assert!(desk.was_told(|e| matches!(e, DictationEvent::Level(_))));
    assert_eq!(desk.finish(), "", "nothing was said");
}

#[test]
fn a_cancelled_dictation_returns_nothing_and_keeps_the_model() {
    let desk = Desk::new();
    assert_eq!(
        desk.dictations.finish().unwrap_err().code,
        ErrorCode::InvalidState
    );
    desk.start();
    desk.hear(2000, 5000);
    wait("a draft", || desk.shows("w5"));
    let again = desk.dictations.start(true).unwrap_err();
    assert_eq!(again.code, ErrorCode::InvalidState);
    desk.dictations.cancel();
    assert!(!desk.is_open() && !desk.dictations.is_running());
    let told = lock(&desk.told).len();
    assert!(desk.dictations.finish().is_err());

    // Also while somebody waits for the text, and while a model loads.
    desk.start();
    desk.hear(1000, 6000);
    desk.memory.stuck.store(true, Ordering::SeqCst);
    let dictations = desk.dictations.clone();
    let finishing = std::thread::spawn(move || dictations.finish());
    wait("the microphone to close", || !desk.is_open());
    desk.dictations.cancel();
    let error = finishing.join().unwrap().unwrap_err();
    assert_eq!(error.code, ErrorCode::Cancelled);
    desk.memory.stuck.store(false, Ordering::SeqCst);
    let later = lock(&desk.told)[told..].to_vec();
    assert!(!later.iter().any(|e| matches!(e, DictationEvent::Ended(_))));

    desk.start();
    desk.hear(1000, 7000);
    assert_eq!(desk.finish(), "w7", "nothing of the ones before");
    assert_eq!(desk.loads(), ["a"], "loaded once for all of them");
}

#[test]
fn without_live_words_the_text_comes_at_the_end() {
    let desk = Desk::new();
    desk.dictations.start(false).unwrap();
    wait("the microphone", || desk.is_open());
    desk.hear(2000, 5000);
    desk.hear(1000, 0);
    desk.hear(2000, 6000);
    assert_eq!(desk.finish(), "w5 w6");
    assert!(!desk.shows("w"));
    let read = desk.memory.read.load(Ordering::SeqCst);
    assert_eq!(read, 2, "each line once");
}

#[test]
fn it_ends_after_a_minute_without_speech_and_keeps_the_text() {
    let desk = Desk::new();
    desk.start();
    desk.hear(1000, 5000);
    for _ in 0..59 {
        assert!(desk.hear(1000, 0));
        std::thread::sleep(Duration::from_millis(2));
    }
    // Speaking in between counts from the beginning again.
    desk.hear(1000, 6000);
    std::thread::sleep(Duration::from_millis(300));
    assert!(desk.is_open());
    desk.hear(62_000, 0);
    wait("the end", || desk.has_ended());
    assert!(desk.was_told(|e| *e == DictationEvent::Ended(None)));
    assert!(!desk.is_open() && !desk.dictations.is_running());
    assert_eq!(desk.finish(), "w5 w6");
    assert!(desk.dictations.finish().is_err(), "once");
}

#[test]
fn it_ends_after_ten_minutes() {
    let desk = Desk::new();
    desk.dictations.start(false).unwrap();
    wait("the microphone", || desk.is_open());
    let mut heard = 0;
    while heard < 700 && desk.hear(1000, 5000) {
        heard += 1;
        if heard % 20 == 0 {
            std::thread::sleep(Duration::from_millis(50));
        }
        if heard >= 600 {
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    assert!((600..620).contains(&heard), "{heard} s");
    wait("the end", || desk.has_ended());
    assert!(desk.was_told(|e| *e == DictationEvent::Ended(None)));
    let lines = desk.finish().split(' ').count();
    assert!(lines >= 40, "{lines} lines of at most 15 s");
}

#[test]
fn too_much_waiting_sound_is_an_error_and_not_a_gap() {
    let desk = Desk::new();
    desk.memory.stuck.store(true, Ordering::SeqCst);
    desk.start();
    desk.hear(1000, 5000);
    desk.hear(420_000, 0);
    desk.memory.stuck.store(false, Ordering::SeqCst);
    wait("the end", || desk.has_ended());
    assert!(desk.was_told(|e| matches!(e, DictationEvent::Ended(Some(_)))));
    assert_eq!(desk.finish(), "w5");
    let ends = lock(&desk.told);
    let ends = ends
        .iter()
        .filter(|e| matches!(e, DictationEvent::Ended(_)));
    assert_eq!(ends.count(), 1);
}

#[test]
fn problems_at_the_start_have_a_reason() {
    let desk = Desk::new();
    desk.settings(|s| s.speech_model = "missing".into());
    let error = desk.dictations.start(true).unwrap_err();
    assert_eq!(error.code, ErrorCode::ModelMissing);
    assert_eq!(desk.microphone.opened.load(Ordering::SeqCst), 0);

    desk.settings(|s| s.speech_model = "a".into());
    let refused = AppError::new(ErrorCode::PermissionDenied, "Not allowed.");
    *lock(&desk.microphone.error) = Some(refused.clone());
    desk.dictations.start(true).unwrap();
    wait("the reason", || desk.has_ended());
    assert!(desk.was_told(|e| *e == DictationEvent::Ended(Some(refused.clone()))));
    assert_eq!(desk.dictations.finish().unwrap_err(), refused);
    assert!(desk.loads().is_empty(), "no model without a microphone");
}

#[test]
fn a_model_that_fails_leaves_the_words_before_it() {
    let desk = Desk::new();
    desk.start();
    desk.hear(1000, 5000);
    desk.hear(1000, 0);
    wait("a line", || desk.shows("w5 "));
    desk.memory.broken.store(true, Ordering::SeqCst);
    desk.hear(2000, 6000);
    wait("the end", || desk.has_ended());
    assert!(!desk.is_open());
    assert_eq!(desk.finish(), "w5");
    wait("the failed model to leave", || desk.in_memory().is_empty());
    desk.memory.broken.store(false, Ordering::SeqCst);
    desk.start();
    desk.hear(1000, 7000);
    assert_eq!(desk.finish(), "w7");
}

#[test]
fn lines_invented_for_a_noise_are_left_out() {
    let desk = Desk::new();
    desk.start();
    desk.hear(1000, 5000);
    desk.hear(1000, 0);
    desk.hear(1000, 1500);
    assert_eq!(desk.finish(), "w5");
}

#[test]
fn each_line_has_a_language_of_its_own() {
    let desk = Desk::new();
    desk.settings(|s| {
        s.default_language = None;
        s.candidate_languages = vec!["en".into(), "ta".into()];
    });
    desk.start();
    for level in [5000, 12_000, 6000] {
        desk.hear(2000, level);
        desk.hear(1000, 0);
    }
    assert_eq!(desk.finish(), "w5 w12 w6");
    let mut asked = lock(&desk.memory.languages).clone();
    asked.dedup();
    let asked: Vec<_> = asked.iter().map(|l| l.as_deref().unwrap()).collect();
    assert_eq!(asked, ["en", "ta", "en"]);
}

#[test]
fn models_are_told_the_words_of_the_dictionary() {
    let desk = Desk::new();
    desk.settings(|s| {
        s.dictionary = vec![DictionaryWord {
            heard: String::new(),
            write: "Exa Project".into(),
        }]
    });
    desk.start();
    desk.hear(2000, 5000);
    desk.finish();
    assert_eq!(*lock(&desk.memory.hints), ["Exa Project"]);
}

#[test]
fn a_meeting_goes_on_while_a_dictation_starts_and_ends() {
    let desk = Desk::new();
    let mut meeting = desk.meeting(None);
    meeting.hear(2000, 4000);
    meeting.hear(1000, 0);
    wait("a line", || settled(&meeting) == ["w4"]);

    desk.start();
    desk.hear(2000, 5000);
    meeting.hear(2000, 6000);
    meeting.hear(1000, 0);
    wait("the meeting's line", || settled(&meeting) == ["w4", "w6"]);
    assert_eq!(desk.finish(), "w5");

    meeting.hear(2000, 7000);
    meeting.hear(1000, 0);
    wait("a line afterwards", || {
        settled(&meeting) == ["w4", "w6", "w7"]
    });
    assert_eq!(desk.end(meeting).lines.len(), 3);
    assert_eq!(desk.loads(), ["a"], "both share one model");
    let states = lock(&desk.meeting);
    let on = states.iter().position(|t| t.state == LiveState::On);
    let mut later = states[on.unwrap()..].iter();
    assert!(later.all(|t| t.state == LiveState::On));
}

#[test]
fn a_dictation_goes_on_while_a_meeting_starts_and_ends() {
    let desk = Desk::new();
    desk.start();
    desk.hear(2000, 5000);
    wait("a draft", || desk.shows("w5"));
    let mut meeting = desk.meeting(None);
    meeting.hear(2000, 6000);
    meeting.hear(1000, 0);
    wait("the meeting's line", || settled(&meeting) == ["w6"]);
    desk.end(meeting);
    desk.hear(1000, 0);
    desk.hear(1000, 7000);
    assert_eq!(desk.finish(), "w5 w7");
    assert_eq!(desk.loads(), ["a"]);
}

fn installed(id: &str, languages: &[&str]) -> ModelDescriptor {
    ModelDescriptor {
        languages: languages.iter().map(|l| l.to_string()).collect(),
        ..descriptor(id, ModelPurpose::SpeechToText)
    }
}

#[test]
fn a_meeting_that_needs_another_model_waits_for_the_dictation() {
    let desk = Desk::new();
    let models = vec![installed("a", &["en"]), installed("b", &["ta"])];
    *lock(&desk.memory.installed) = models;
    desk.settings(|s| s.candidate_languages = vec!["en".into()]);
    desk.start();
    desk.hear(2000, 5000);
    wait("a draft", || desk.shows("w5"));
    desk.settings(|s| s.speech_model = "b".into());
    let mut meeting = desk.meeting(Some("ta"));
    meeting.hear(2000, 12_000);
    meeting.hear(1000, 0);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(meeting.live.text().state, LiveState::Starting);
    assert_eq!(desk.finish(), "w5");
    wait("the meeting's line", || settled(&meeting) == ["w12"]);
    assert_eq!(desk.loads(), ["a", "b"]);
    assert!(!desk.memory.together.load(Ordering::SeqCst));
    desk.end(meeting);
}

#[test]
fn a_dictation_takes_the_model_of_the_meeting_if_that_knows_the_language() {
    let desk = Desk::new();
    let models = vec![installed("a", &["en"]), installed("b", &["en", "ta"])];
    *lock(&desk.memory.installed) = models;
    desk.settings(|s| {
        s.speech_model = "b".into();
        s.candidate_languages = vec!["en".into()];
    });
    let meeting = desk.meeting(Some("ta"));
    wait("the meeting's model", || {
        meeting.live.text().state == LiveState::On
    });
    desk.settings(|s| s.speech_model = "a".into());
    desk.start();
    desk.hear(1000, 5000);
    assert_eq!(desk.finish(), "w5");
    assert_eq!(desk.loads(), ["b"]);
    desk.end(meeting);
}

#[test]
fn a_followed_line_never_loses_its_beginning_to_a_dictation() {
    let desk = Desk::new();
    desk.memory.follows.store(true, Ordering::SeqCst);
    let mut meeting = desk.meeting(None);
    meeting.hear(1000, 4000);
    wait("a followed line", || {
        let lines = meeting.live.text().lines;
        lines.iter().any(|l| l.text == "follows from w4")
    });
    desk.start();
    desk.hear(1000, 5000);
    for _ in 0..20 {
        meeting.hear(200, 6000);
        desk.hear(200, 5000);
        std::thread::sleep(Duration::from_millis(30));
    }
    assert_eq!(desk.finish(), "w5");
    meeting.hear(1000, 0);
    wait("the whole line", || settled(&meeting) == ["w4 w6"]);
    for t in lock(&desk.meeting).iter() {
        for line in &t.lines {
            assert!(line.text.contains("w4"), "{}", line.text);
        }
    }
    // The next line is followed again.
    meeting.hear(1000, 7000);
    wait("a followed line again", || {
        let lines = meeting.live.text().lines;
        lines.iter().any(|l| l.text == "follows from w7")
    });
    desk.end(meeting);
}

#[test]
fn a_job_gives_way_and_begins_again_once_nobody_listens() {
    let desk = Desk::new();
    desk.memory.delay_ms.store(100, Ordering::SeqCst);
    let parts: Vec<_> = (0..12).flat_map(|_| [(20_000, 9000), (3000, 0)]).collect();
    let wav = desk.bench.wav("a.wav", &parts);
    let id = desk.engine.import(&wav, None, false).unwrap().id;
    let status = || desk.engine.store.meeting(&id).unwrap().status;
    wait("the job to read", || {
        desk.memory.read.load(Ordering::SeqCst) >= 2
    });
    desk.start();
    wait("the job to give way", || !desk.engine.queue.is_running());
    assert_eq!(status(), MeetingStatus::Queued);
    let meeting = desk.meeting(None);
    desk.hear(1000, 5000);
    assert_eq!(desk.finish(), "w5");
    std::thread::sleep(Duration::from_millis(1500));
    assert!(!desk.engine.queue.is_running(), "the meeting is still on");
    desk.start();
    desk.end(meeting);
    std::thread::sleep(Duration::from_millis(1500));
    assert!(!desk.engine.queue.is_running(), "and now a dictation");
    let ended = Instant::now();
    desk.dictations.cancel();
    wait("the job to go on", || desk.engine.queue.is_running());
    assert!(ended.elapsed() >= Duration::from_millis(900), "too soon");
    wait("the transcript", || {
        !matches!(status(), MeetingStatus::Queued | MeetingStatus::Processing)
    });
    assert!(matches!(
        status(),
        MeetingStatus::Ready | MeetingStatus::NeedsReview
    ));
}

/// A service hears it and nothing tidies it, so this Mac's models are not
/// needed: a person who dictates all day must not keep a meeting waiting.
#[test]
fn a_dictation_that_needs_no_model_leaves_a_job_alone() {
    let desk = Desk::new();
    desk.settings(|s| {
        s.online.connected.push(OnlineApp::Codex);
        s.online.voice = Some(VoiceService::Codex);
        // Only imported recordings are written on this Mac then.
        s.writing.fix_grammar = false;
        s.writing.rewrite = false;
    });
    desk.memory.delay_ms.store(100, Ordering::SeqCst);
    let parts: Vec<_> = (0..12).flat_map(|_| [(20_000, 9000), (3000, 0)]).collect();
    let wav = desk.bench.wav("a.wav", &parts);
    let id = desk.engine.import(&wav, None, false).unwrap().id;
    let status = || desk.engine.store.meeting(&id).unwrap().status;
    let attempts = || desk.engine.jobs().unwrap()[0].attempt;
    wait("the job to read", || {
        desk.memory.read.load(Ordering::SeqCst) >= 2
    });
    let before = attempts();
    for _ in 0..2 {
        desk.start();
        desk.hear(1000, 5000);
        assert!(desk.engine.queue.is_running(), "it goes on beside it");
        assert_eq!(status(), MeetingStatus::Processing);
        assert_eq!(desk.finish(), "w5");
        assert!(!desk.engine.queue.rests(), "nothing waited, nothing rests");
    }
    assert_eq!(attempts(), before, "never put back in the queue");

    // What is said about a selected text is for a model of this Mac, and so
    // is a dictation that is tidied: then the job gives way as ever.
    desk.dictations.start_for(true, true).unwrap();
    wait("the job to give way", || !desk.engine.queue.is_running());
    wait("the reason", || {
        desk.engine.jobs().unwrap()[0].waits_for == Some(JobWait::Dictation)
    });
    desk.dictations.cancel();
    wait("the rest after it", || desk.engine.queue.rests());
    wait("the job to go on", || desk.engine.queue.is_running());
    assert_eq!(desk.engine.jobs().unwrap()[0].waits_for, None);
    desk.settings(|s| s.writing.fix_grammar = true);
    desk.start();
    wait("the job to give way again", || {
        !desk.engine.queue.is_running()
    });
    desk.dictations.cancel();
}

#[test]
fn a_style_for_one_app_needs_the_model_everywhere() {
    let online: Choice = (VoiceService::Codex.model_id().to_owned(), false);
    let local: Choice = ("a".into(), true);
    let mut settings = Settings::default();
    settings.writing.fix_grammar = false;
    settings.writing.rewrite = false;
    assert!(needs_no_model(&settings, &online));
    assert!(!needs_no_model(&settings, &local));
    settings.writing.rewrite = true;
    settings.writing.style = WritingStyle::Polished;
    assert!(needs_no_model(&settings, &online), "their own words");
    settings.writing.app_styles.push(AppStyle {
        app: "com.example.mail".into(),
        name: "Mail".into(),
        style: WritingStyle::Professional,
    });
    assert!(!needs_no_model(&settings, &online));
    settings.writing.app_styles.clear();
    settings.writing.fix_grammar = true;
    assert!(!needs_no_model(&settings, &online));
}

#[test]
fn the_model_stays_for_a_while_and_then_leaves() {
    let desk = Desk::new();
    desk.settings(|s| s.idle_unload_seconds = 3);
    for _ in 0..2 {
        desk.start();
        desk.hear(1000, 5000);
        assert_eq!(desk.finish(), "w5");
        assert_eq!(desk.in_memory(), ["a"]);
    }
    assert_eq!(desk.loads(), ["a"]);
    wait("the model to leave", || desk.in_memory().is_empty());
}

#[test]
fn a_service_stays_connected_until_it_is_switched_off() {
    let desk = Desk::new();
    desk.settings(|s| {
        s.idle_unload_seconds = 0;
        s.online.connected.push(OnlineApp::Codex);
        s.online.voice = Some(VoiceService::Codex);
    });
    let service = VoiceService::Codex.model_id();
    for _ in 0..2 {
        desk.start();
        desk.hear(1000, 5000);
        assert_eq!(desk.finish(), "w5");
        std::thread::sleep(Duration::from_millis(1200));
        assert_eq!(desk.in_memory(), [service]);
    }
    assert_eq!(desk.loads(), [service], "connected once");
    assert!(
        desk.engine.queue.text_room(true).is_some(),
        "it is in nobody's way"
    );
    assert_eq!(desk.in_memory(), [service]);
    desk.settings(|s| s.online.voice = None);
    wait("the connection to end", || desk.in_memory().is_empty());
}

#[test]
fn a_kept_model_makes_room_for_another_one() {
    let desk = Desk::new();
    desk.start();
    desk.hear(1000, 5000);
    assert_eq!(desk.finish(), "w5");
    desk.settings(|s| s.speech_model = "b".into());
    let meeting = desk.meeting(None);
    wait("the other model", || {
        meeting.live.text().state == LiveState::On
    });
    assert_eq!(desk.in_memory(), ["b"]);
    desk.end(meeting);
    desk.start();
    desk.hear(1000, 6000);
    assert_eq!(desk.finish(), "w6");
    // The next one with yet another model.
    desk.settings(|s| s.speech_model = "c".into());
    desk.start();
    desk.hear(1000, 7000);
    assert_eq!(desk.finish(), "w7");
    assert_eq!(desk.in_memory(), ["c"]);
    assert!(!desk.memory.together.load(Ordering::SeqCst));
}

#[test]
fn a_text_model_waits_for_a_dictation_and_then_gets_the_memory() {
    let desk = Desk::new();
    let queue = &desk.engine.queue;
    desk.start();
    assert!(queue.text_room(true).is_none());
    assert!(!queue.is_recording(), "it is not a meeting");
    desk.hear(1000, 5000);
    assert_eq!(desk.finish(), "w5");
    assert!(queue.text_room(false).is_none(), "another may follow");
    assert_eq!(desk.in_memory(), ["a"]);
    // The writer has nothing to do, and would withdraw what is asked here.
    wait("a question to get its room", || {
        queue.text_room(true).is_some()
    });
    assert!(desk.in_memory().is_empty());
}

#[test]
fn quitting_ends_a_dictation_at_once() {
    let desk = Desk::new();
    desk.memory.stuck.store(true, Ordering::SeqCst);
    desk.start();
    desk.hear(1000, 5000);
    let began = Instant::now();
    desk.dictations.shutdown();
    desk.engine.shutdown();
    assert!(began.elapsed() < Duration::from_secs(4));
    assert!(!desk.is_open() && desk.in_memory().is_empty());
}

struct Lines(Mutex<String>);

impl log::Log for Lines {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }
    fn log(&self, record: &log::Record) {
        lock(&self.0).push_str(&format!("{}\n", record.args()));
    }
    fn flush(&self) {}
}

static LOG: Lines = Lines(Mutex::new(String::new()));

#[test]
fn what_is_dictated_is_in_no_file_log_or_debug_text() {
    log::set_logger(&LOG).unwrap();
    log::set_max_level(log::LevelFilter::Trace);
    let desk = Desk::new();
    desk.start();
    desk.hear(2000, 30_000);
    desk.hear(1000, 0);
    wait("the words", || desk.shows(MARKER));
    desk.memory.broken.store(true, Ordering::SeqCst);
    desk.hear(2000, 30_000);
    wait("the end", || desk.has_ended());
    let debug = format!("{:?}", lock(&desk.told));
    assert_eq!(desk.finish(), MARKER);
    assert!(!debug.contains(MARKER));
    let log = lock(&LOG.0).clone();
    assert!(log.contains("dictation ended early") && !log.contains(MARKER));

    let mut folders = vec![desk.bench.dir.path().to_owned()];
    let mut files = 0;
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            files += 1;
            let held = std::fs::read(&path).unwrap_or_default();
            let mut parts = held.windows(MARKER.len());
            assert!(!parts.any(|w| w == MARKER.as_bytes()));
        }
    }
    assert!(files > 0);
}

#[test]
fn each_model_choice_says_whether_it_uses_the_gpu() {
    let desk = Desk::new();
    desk.settings(|s| s.hardware_acceleration = false);
    let settings = desk.engine.store.settings().unwrap();
    let choice: Choice = models::choose(&*desk.providers, &desk.engine.queue, &settings).unwrap();
    assert_eq!(choice, ("a".into(), false));
}

#[test]
fn the_history_is_kept_only_when_it_is_wanted() {
    let desk = Desk::new();
    let done = || prepared("See you", &Settings::default()).finished(None);
    let kept = || desk.engine.store.dictations(None).unwrap().len();
    desk.settings(|s| s.dictation_history = false);
    desk.engine.keep_dictation(&done(), Some("Mail"));
    assert_eq!(kept(), 0);
    desk.settings(|s| s.dictation_history = true);
    desk.engine.keep_dictation(&done(), Some("Mail"));
    let nothing = prepared(" ", &Settings::default()).finished(None);
    desk.engine.keep_dictation(&nothing, None);
    assert_eq!(kept(), 1);
}

#[test]
fn the_last_dictation_comes_from_the_history_of_a_person_who_keeps_one() {
    let desk = Desk::new();
    let last = || desk.engine.last_dictation().map(|text| text.to_string());
    assert_eq!(last(), None, "nothing was dictated yet");
    for heard in ["See you", "Until Friday"] {
        let done = prepared(heard, &Settings::default()).finished(None);
        desk.engine.keep_dictation(&done, Some("Mail"));
    }
    let typed = desk.engine.store.dictations(None).unwrap()[0].text.clone();
    assert_eq!(last(), Some(typed), "as it was typed, and the newest");
    // Pasting it reads it only: there is no entry more.
    assert_eq!(desk.engine.store.dictations(None).unwrap().len(), 2);
    // One left from before is not what was said last.
    desk.settings(|s| s.dictation_history = false);
    assert_eq!(last(), None);
}
