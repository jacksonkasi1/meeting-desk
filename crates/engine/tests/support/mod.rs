//! Fake models with the real encrypted store and queue. "Speech" is a tone:
//! its loudness decides the speaker, and each window yields known words.

use md_engine::{Engine, Event, Providers};
use md_store::{MemorySecretStore, Store};
use md_types::*;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Fakes {
    pub transcribed: AtomicUsize,
    /// How often speech was looked for, speakers were told apart, and a voice
    /// was taken from a piece of sound.
    pub detected: AtomicUsize,
    pub diarized: AtomicUsize,
    pub embedded: AtomicUsize,
    /// Taking a voice takes this many milliseconds.
    pub embed_ms: AtomicUsize,
    /// It fails once, when this many voices have been taken.
    pub embed_fails_at: Mutex<Option<usize>>,
    pub largest_input: AtomicUsize,
    /// Fail with a worker crash once this many windows are done.
    pub crash_after: Mutex<Option<usize>>,
    pub slow: AtomicBool,
    pub loaded: AtomicUsize,
    /// True if speech and speaker models were ever loaded together.
    pub loaded_together: AtomicBool,
    /// The quiet voice speaks Hindi and the loud one English.
    pub bilingual: AtomicBool,
    /// The diarizer gives this turn to the wrong person.
    pub misheard_turn: Mutex<Option<usize>>,
    /// Languages the speech model claims. Empty means any.
    pub languages: Mutex<Vec<String>>,
    /// Loading the speech model fails with this.
    pub speech_load_error: Mutex<Option<AppError>>,
    /// Every attempt to tell speakers apart fails with this.
    pub speaker_error: Mutex<Option<AppError>>,
    /// The model that tells speakers apart is not installed.
    pub no_speaker_model: AtomicBool,
    /// Which languages the speech model was asked for, None to recognise it.
    pub asked_language: Mutex<Vec<Option<String>>>,
    /// The speech adapter panics with this text.
    pub speech_panic: Mutex<Option<String>>,
    /// Each sentence ends with the name of the model that wrote it.
    pub sign_text: AtomicBool,
    /// The speech model follows speech instead of reading it again.
    pub follows: AtomicBool,
    /// Sound it was given for the line it is following.
    pub followed: Mutex<Vec<i16>>,
    /// Milliseconds of speech it was given to follow, in all.
    pub followed_ms: AtomicUsize,
    /// What it still knows of the line that ended.
    pub rest_of_line: Mutex<Option<String>>,
    /// How often it is asked for that before it tells.
    pub rest_waits: AtomicUsize,
    /// The speech model does not say when each word was said.
    pub no_word_times: AtomicBool,
    /// Voice services that were asked for, with the key they were given.
    pub services: Mutex<Vec<(VoiceService, Option<String>)>>,
    /// The person switched the voice service off.
    pub service_is_off: AtomicBool,
    speech_loaded: AtomicBool,
    pub writer: FakeWriter,
}

type Answer = dyn Fn(&Prompt) -> Result<String> + Send + Sync;

/// The model that writes text.
#[derive(Default)]
pub struct FakeWriter {
    /// What it says. None when no such model is installed.
    pub answer: Mutex<Option<Arc<Answer>>>,
    pub asked: Mutex<Vec<Prompt>>,
    /// 0 stands for 8192. A token is four letters.
    pub context: AtomicUsize,
    /// It writes until it is stopped.
    pub endless: AtomicBool,
    /// Whether it is doing so now.
    pub going_on: AtomicBool,
    pub loads: AtomicUsize,
    loaded: AtomicBool,
}

#[allow(dead_code)]
impl FakeWriter {
    pub fn says(&self, answer: impl Fn(&Prompt) -> Result<String> + Send + Sync + 'static) {
        *self.answer.lock().unwrap() = Some(Arc::new(answer));
    }

    pub fn is_loaded(&self) -> bool {
        self.loaded.load(Ordering::SeqCst)
    }

    pub fn asked(&self) -> Vec<Prompt> {
        self.asked.lock().unwrap().clone()
    }
}

#[allow(dead_code)]
impl Fakes {
    pub fn speech_is_loaded(&self) -> bool {
        self.speech_loaded.load(Ordering::SeqCst)
    }
}

struct Fake(Arc<Fakes>, ModelDescriptor);

impl ModelProvider for Fake {
    fn descriptor(&self) -> &ModelDescriptor {
        &self.1
    }
    fn load(&mut self) -> Result<()> {
        if self.1.purpose == ModelPurpose::SpeechToText {
            if let Some(e) = self.0.speech_load_error.lock().unwrap().clone() {
                return Err(e);
            }
            self.0.speech_loaded.store(true, Ordering::SeqCst);
            if self.0.writer.is_loaded() {
                self.0.loaded_together.store(true, Ordering::SeqCst);
            }
        }
        self.0.loaded.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
    fn unload(&mut self) {
        if self.1.purpose == ModelPurpose::SpeechToText {
            self.0.speech_loaded.store(false, Ordering::SeqCst);
        }
        if self.1.purpose == ModelPurpose::Summary {
            self.0.writer.loaded.store(false, Ordering::SeqCst);
        }
    }
    fn health(&self) -> Health {
        Health::Loaded
    }
}

impl Fake {
    fn saw(&self, pcm: &[i16]) {
        self.0.largest_input.fetch_max(pcm.len(), Ordering::SeqCst);
    }
}

const FRAME: usize = 1600;
/// Speech this quiet mixes Hindi and English in one sentence.
#[allow(dead_code)]
pub const MIXED_SPEECH: i32 = 2000;

/// From here on a sound is music and not speech.
#[allow(dead_code)]
pub const MUSIC: i32 = 31_000;

fn loudness(frame: &[i16]) -> i32 {
    frame
        .iter()
        .map(|s| i32::from(s.unsigned_abs()))
        .max()
        .unwrap_or(0)
}

/// (start_ms, end_ms, speaker) runs of 100 ms frames.
fn runs(pcm: &[i16]) -> Vec<(i64, i64, u32)> {
    let mut out: Vec<(i64, i64, u32)> = Vec::new();
    for (i, f) in pcm.chunks(FRAME).enumerate() {
        let who = match loudness(f) {
            0..=500 => continue,
            501..=9000 => 1,
            // Music: loud, and nobody speaks. It also covers a voice under it.
            MUSIC.. => continue,
            _ => 0,
        };
        let at = i as i64 * 100;
        match out.last_mut() {
            Some(r) if r.1 == at && r.2 == who => r.1 += 100,
            _ => out.push((at, at + 100, who)),
        }
    }
    out
}

impl SpeechToTextProvider for Fake {
    fn transcribe(
        &mut self,
        pcm: &[i16],
        options: &TranscribeOptions,
        cancel: &CancelToken,
    ) -> Result<Vec<SpeechSegment>> {
        if VoiceService::of_model(&self.1.id).is_some()
            && self.0.service_is_off.load(Ordering::SeqCst)
        {
            return Err(AppError::new(ErrorCode::ModelMissing, "Off."));
        }
        self.saw(pcm);
        cancel.check()?;
        if self.0.slow.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(50));
        }
        let panic = self.0.speech_panic.lock().unwrap().clone();
        if let Some(words) = panic {
            panic!("{words}");
        }
        let done = self.0.transcribed.fetch_add(1, Ordering::SeqCst);
        if self
            .0
            .crash_after
            .lock()
            .unwrap()
            .is_some_and(|n| done >= n)
        {
            return Err(AppError::new(
                ErrorCode::WorkerCrashed,
                "The speech model stopped unexpectedly.",
            ));
        }
        if !runs(pcm).is_empty() {
            let mut asked = self.0.asked_language.lock().unwrap();
            asked.push(options.language.clone());
        }
        let last = if self.0.sign_text.load(Ordering::SeqCst) {
            format!(" {}.", self.1.id)
        } else {
            " speaks.".into()
        };
        let timed = !self.0.no_word_times.load(Ordering::SeqCst);
        Ok(runs(pcm)
            .into_iter()
            .map(|(start_ms, end_ms, who)| {
                let half = (end_ms - start_ms) / 2;
                let word = |text: &str, a, b| Word {
                    start_ms: a,
                    end_ms: b,
                    text: text.into(),
                    probability: 0.9,
                };
                SpeechSegment {
                    start_ms,
                    end_ms,
                    text: format!(" voice{who}{last}"),
                    language: options.language.clone().or(Some("en".into())),
                    words: if timed {
                        vec![
                            word(&format!(" voice{who}"), start_ms, start_ms + half),
                            word(&last, start_ms + half, end_ms),
                        ]
                    } else {
                        vec![]
                    },
                    no_speech_probability: 0.0,
                    confidence: 0.9,
                }
            })
            .collect())
    }

    fn listen(
        &mut self,
        pcm: &[i16],
        _: &TranscribeOptions,
        new_line: bool,
        cancel: &CancelToken,
    ) -> Result<Option<String>> {
        cancel.check()?;
        if !self.0.follows.load(Ordering::SeqCst) {
            return Ok(None);
        }
        let mut followed = self.0.followed.lock().unwrap();
        if new_line {
            followed.clear();
        }
        followed.extend_from_slice(pcm);
        let speech = pcm.iter().filter(|s| s.abs() > 500).count() / 16;
        self.0.followed_ms.fetch_add(speech, Ordering::SeqCst);
        let heard = followed.iter().filter(|s| s.abs() > 500).count() / 16;
        Ok(Some(format!("heard {heard}")))
    }

    fn rest_of_line(&mut self) -> Option<String> {
        let waits = &self.0.rest_waits;
        if waits.load(Ordering::SeqCst) > 0 {
            waits.fetch_sub(1, Ordering::SeqCst);
            return None;
        }
        self.0.rest_of_line.lock().unwrap().take()
    }

    fn may_repeat(&self) -> bool {
        VoiceService::of_model(&self.1.id).is_none()
    }

    fn detect_language(
        &mut self,
        pcm: &[i16],
        candidates: &[String],
        _: &CancelToken,
    ) -> Result<Option<(String, f32)>> {
        if !self.0.bilingual.load(Ordering::SeqCst) {
            return Ok(None);
        }
        // A sentence in two languages looks like a third one.
        if loudness(pcm) <= MIXED_SPEECH && !candidates.iter().any(|c| c == "hi") {
            return Ok(Some(("ml".into(), 0.4)));
        }
        let quiet = loudness(pcm) <= 9000;
        Ok(Some((if quiet { "hi" } else { "en" }.into(), 0.95)))
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        self.unload();
    }
}

impl TextProvider for Fake {
    fn context_tokens(&self) -> u32 {
        match self.0.writer.context.load(Ordering::SeqCst) {
            0 => 8192,
            n => n as u32,
        }
    }

    fn count_tokens(&mut self, text: &str, cancel: &CancelToken) -> Result<u32> {
        cancel.check()?;
        let writer = &self.0.writer;
        if !writer.loaded.swap(true, Ordering::SeqCst) {
            writer.loads.fetch_add(1, Ordering::SeqCst);
        }
        if self.0.speech_is_loaded() {
            self.0.loaded_together.store(true, Ordering::SeqCst);
        }
        Ok(text.chars().count().div_ceil(4) as u32)
    }

    fn generate(&mut self, prompt: &Prompt, cancel: &CancelToken) -> Result<String> {
        let whole = format!("{}{}", prompt.instructions, prompt.material);
        let used = self.count_tokens(&whole, cancel)? + prompt.max_tokens;
        assert!(used <= self.context_tokens(), "the prompt is too long");
        self.0.writer.asked.lock().unwrap().push(prompt.clone());
        while self.0.writer.endless.load(Ordering::SeqCst) {
            self.0.writer.going_on.store(true, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(5));
            if cancel.is_cancelled() {
                self.0.writer.going_on.store(false, Ordering::SeqCst);
                return Err(AppError::cancelled());
            }
        }
        self.0.writer.going_on.store(false, Ordering::SeqCst);
        let answer = self.0.writer.answer.lock().unwrap().clone();
        answer.expect("a model")(prompt)
    }
}

impl VoiceActivityProvider for Fake {
    fn detect(&mut self, pcm: &[i16], _: &CancelToken) -> Result<Vec<Span>> {
        self.saw(pcm);
        self.0.detected.fetch_add(1, Ordering::SeqCst);
        Ok(runs(pcm)
            .into_iter()
            .map(|(start_ms, end_ms, _)| Span { start_ms, end_ms })
            .collect())
    }
}

impl SpeakerDiarizationProvider for Fake {
    fn diarize(
        &mut self,
        pcm: &[i16],
        _: Option<u32>,
        _: &CancelToken,
    ) -> Result<Vec<SpeakerTurn>> {
        self.saw(pcm);
        self.0.diarized.fetch_add(1, Ordering::SeqCst);
        if self.0.speech_loaded.load(Ordering::SeqCst) {
            self.0.loaded_together.store(true, Ordering::SeqCst);
        }
        if let Some(e) = self.0.speaker_error.lock().unwrap().clone() {
            return Err(e);
        }
        // Real diarizers number speakers per call, in order of appearance.
        let runs = runs(pcm);
        let first = runs.first().map_or(0, |r| r.2);
        let wrong = *self.0.misheard_turn.lock().unwrap();
        Ok(runs
            .into_iter()
            .enumerate()
            .map(|(i, (start_ms, end_ms, who))| SpeakerTurn {
                start_ms,
                end_ms,
                speaker: who ^ first ^ u32::from(wrong == Some(i)),
            })
            .collect())
    }
}

impl SpeakerEmbeddingProvider for Fake {
    fn embed(&mut self, pcm: &[i16], _: &CancelToken) -> Result<Option<Vec<f32>>> {
        let done = self.0.embedded.fetch_add(1, Ordering::SeqCst);
        let wait = self.0.embed_ms.load(Ordering::SeqCst) as u64;
        std::thread::sleep(Duration::from_millis(wait));
        let mut fails = self.0.embed_fails_at.lock().unwrap();
        if fails.take_if(|at| *at == done).is_some() {
            return Err(AppError::internal("The voice could not be taken."));
        }
        drop(fails);
        Ok(Some(if loudness(pcm) > 9000 {
            vec![1.0, 0.0]
        } else {
            vec![0.0, 1.0]
        }))
    }
}

pub fn descriptor(id: &str, purpose: ModelPurpose) -> ModelDescriptor {
    ModelDescriptor {
        id: id.into(),
        name: id.into(),
        version: "1".into(),
        purpose,
        runtime: "fake".into(),
        languages: vec![],
        platforms: vec![],
        memory_bytes: 0,
        gpu: false,
        word_timestamps: true,
        phrase_by_phrase: false,
        license: String::new(),
        files: vec![],
        bundled: false,
        recommended: false,
        maker: String::new(),
        summary: String::new(),
        speed: None,
        accuracy: Default::default(),
        live: true,
    }
}

pub struct FakeProviders(pub Arc<Fakes>);

impl FakeProviders {
    fn make(&self, id: &str, purpose: ModelPurpose) -> Box<Fake> {
        let descriptor = ModelDescriptor {
            languages: self.0.languages.lock().unwrap().clone(),
            ..descriptor(id, purpose)
        };
        Box::new(Fake(self.0.clone(), descriptor))
    }
}

impl Providers for FakeProviders {
    fn speech(&self, id: &str, _: bool) -> Result<Box<dyn SpeechToTextProvider>> {
        if VoiceService::of_model(id).is_some() && !self.may_hear(id) {
            return Err(AppError::new(ErrorCode::ModelMissing, "Off."));
        }
        Ok(self.make(id, ModelPurpose::SpeechToText))
    }
    fn may_hear(&self, id: &str) -> bool {
        VoiceService::of_model(id).is_none() || !self.0.service_is_off.load(Ordering::SeqCst)
    }
    fn diarizer(&self, id: &str) -> Result<Box<dyn SpeakerDiarizationProvider>> {
        if self.0.no_speaker_model.load(Ordering::SeqCst) {
            return Err(AppError::new(
                ErrorCode::ModelMissing,
                "This model is not installed.",
            ));
        }
        Ok(self.make(id, ModelPurpose::SpeakerDiarization))
    }
    fn embedder(&self, id: &str) -> Result<Box<dyn SpeakerEmbeddingProvider>> {
        // One model does both.
        self.diarizer(id)?;
        Ok(self.make(id, ModelPurpose::SpeakerDiarization))
    }
    fn vad(&self) -> Result<Box<dyn VoiceActivityProvider>> {
        Ok(self.make("vad", ModelPurpose::VoiceActivity))
    }
    fn voice(
        &self,
        service: VoiceService,
        key: Option<zeroize::Zeroizing<String>>,
    ) -> Result<Box<dyn SpeechToTextProvider>> {
        let key = key.map(|k| k.to_string());
        self.0.services.lock().unwrap().push((service, key));
        Ok(self.make(service.model_id(), ModelPurpose::SpeechToText))
    }
    fn text(&self, id: &str, _: bool) -> Result<Box<dyn TextProvider>> {
        if self.0.writer.answer.lock().unwrap().is_none() {
            return Err(AppError::new(
                ErrorCode::ModelMissing,
                "This model is not installed.",
            ));
        }
        Ok(self.make(id, ModelPurpose::Summary))
    }
}

pub struct Bench {
    pub dir: tempfile::TempDir,
    pub secrets: Arc<MemorySecretStore>,
    pub fakes: Arc<Fakes>,
    pub notices: Arc<Mutex<Vec<String>>>,
}

impl Bench {
    pub fn new() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
            secrets: Arc::new(MemorySecretStore::new()),
            fakes: Arc::default(),
            notices: Arc::default(),
        }
    }

    pub fn store(&self) -> Store {
        // Background threads take a moment to release the previous store.
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            match Store::open(&self.dir.path().join("data"), self.secrets.clone()) {
                Ok(store) => return store,
                Err(e) if e.code == ErrorCode::InvalidState && Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                Err(e) => panic!("{e}"),
            }
        }
    }

    pub fn start(&self, store: Store) -> Engine {
        let providers = Arc::new(FakeProviders(self.fakes.clone()));
        self.start_with(store, providers, |_| {})
    }

    /// `watch` runs on the thread that caused the event, so work pauses there.
    pub fn start_with(
        &self,
        store: Store,
        providers: Arc<dyn Providers>,
        watch: impl Fn(&Event) + Send + Sync + 'static,
    ) -> Engine {
        let notices = self.notices.clone();
        let events = Arc::new(move |e: Event| {
            watch(&e);
            if let Event::Notice(n) = e {
                notices.lock().unwrap().push(n.message);
            }
        });
        Engine::start(store, providers, events).unwrap()
    }

    /// A WAV where each entry is (milliseconds, amplitude).
    pub fn wav(&self, name: &str, parts: &[(u32, i16)]) -> PathBuf {
        let mut pcm: Vec<u8> = Vec::new();
        for &(ms, amplitude) in parts {
            for i in 0..ms * 16 {
                let s = (f64::from(i) * 0.2).sin() * f64::from(amplitude);
                pcm.extend((s as i16).to_le_bytes());
            }
        }
        let mut out = Vec::new();
        out.extend(b"RIFF");
        out.extend((36 + pcm.len() as u32).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(16u32.to_le_bytes());
        for v in [1u16, 1] {
            out.extend(v.to_le_bytes());
        }
        out.extend(16_000u32.to_le_bytes());
        out.extend(32_000u32.to_le_bytes());
        for v in [2u16, 16] {
            out.extend(v.to_le_bytes());
        }
        out.extend(b"data");
        out.extend((pcm.len() as u32).to_le_bytes());
        out.extend(pcm);
        let path = self.dir.path().join(name);
        std::fs::write(&path, out).unwrap();
        path
    }
}

pub fn wait_for(engine: &Engine, id: &str, done: impl Fn(&Meeting) -> bool) -> Meeting {
    wait_up_to(Duration::from_secs(45), engine, id, done)
}

pub fn wait_up_to(
    limit: Duration,
    engine: &Engine,
    id: &str,
    done: impl Fn(&Meeting) -> bool,
) -> Meeting {
    let deadline = Instant::now() + limit;
    loop {
        let m = engine.store.meeting(id).unwrap();
        if done(&m) {
            return m;
        }
        assert!(Instant::now() < deadline, "timed out in {:?}", m.status);
        std::thread::sleep(Duration::from_millis(20));
    }
}

pub fn finished(m: &Meeting) -> bool {
    !matches!(m.status, MeetingStatus::Queued | MeetingStatus::Processing)
}
