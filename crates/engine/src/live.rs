//! Words on screen while a recording runs. This is a preview: it is held in
//! memory only, has no speakers, and the full pass afterwards replaces it.
//! It listens to a copy of the audio, so it can never delay or damage the
//! recording itself.

use crate::reader::{ms_to_samples, samples_to_ms};
use crate::{align, languages, legible, windows, Event, Events, Providers};
use md_types::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use zeroize::{Zeroize, Zeroizing};

const LISTEN_EVERY: Duration = Duration::from_millis(100);
/// About a minute of audio per track in the channel while a model loads.
const CHANNEL_CHUNKS: usize = 4096;
/// Silence that ends a sentence.
const PAUSE_MS: i64 = 600;
/// Longest stretch shown as one line.
const LINE_MS: i64 = 15_000;
const LEAST_MS: i64 = 500;
/// Speech needed before a new sentence first appears.
const FIRST_MS: i64 = 700;
/// New speech needed before an unfinished sentence is shown again. A slower
/// model waits for twice the time it needs.
const REFRESH_MS: i64 = 400;
/// A model that answers within this may start a sentence sooner.
const INSTANT: Duration = Duration::from_millis(250);
const INSTANT_FIRST_MS: i64 = 500;
const BEHIND_MS: i64 = 15_000;
const TOO_SLOW_MS: i64 = 90_000;

/// Live words need room for the model beside everyone's other apps.
pub fn supported() -> bool {
    crate::total_memory() >= 16 << 30
}

struct Heard {
    /// Which set of microphones: it changes when the user picks others.
    group: usize,
    /// Microphones in that set.
    tracks: usize,
    track: usize,
    start_us: i64,
    samples: Zeroizing<Vec<i16>>,
}

/// Passes blocks to the encrypted store and copies audio to the preview.
struct Tee {
    writer: Box<dyn BlockWriter>,
    group: usize,
    tracks: usize,
    track: usize,
    preview: SyncSender<Heard>,
}

fn tee(
    writers: Vec<Box<dyn BlockWriter>>,
    group: usize,
    preview: &SyncSender<Heard>,
) -> Vec<Box<dyn BlockWriter>> {
    let tracks = writers.len();
    writers
        .into_iter()
        .enumerate()
        .map(|(track, writer)| {
            Box::new(Tee {
                writer,
                group,
                tracks,
                track,
                preview: preview.clone(),
            }) as Box<dyn BlockWriter>
        })
        .collect()
}

impl BlockWriter for Tee {
    fn write(&mut self, block: PcmBlock) -> Result<()> {
        self.writer.write(block)
    }

    fn preview(&mut self, start_us: i64, samples: &[i16]) {
        // Dropped if the preview is busy: the recording never waits for it.
        let _ = self.preview.try_send(Heard {
            group: self.group,
            tracks: self.tracks,
            track: self.track,
            start_us,
            samples: Zeroizing::new(samples.to_vec()),
        });
    }
}

pub struct Live {
    text: Arc<Mutex<LiveTranscript>>,
    cancel: CancelToken,
    thread: Option<JoinHandle<()>>,
    language: Arc<Mutex<Option<String>>>,
    preview: SyncSender<Heard>,
    groups: AtomicUsize,
}

impl Live {
    /// `make_room` runs first on the preview's own thread and may block until
    /// other work has released its model. What it returns is dropped when the
    /// preview ends.
    pub fn start<R>(
        meeting_id: &str,
        language: Option<String>,
        writers: Vec<Box<dyn BlockWriter>>,
        providers: Arc<dyn Providers>,
        settings: Settings,
        events: Events,
        make_room: impl FnOnce(&CancelToken) -> R + Send + 'static,
    ) -> (Self, Vec<Box<dyn BlockWriter>>) {
        let (preview, heard) = sync_channel(CHANNEL_CHUNKS);
        let writers = tee(writers, 0, &preview);
        let language = Arc::new(Mutex::new(language));
        let text = Arc::new(Mutex::new(LiveTranscript {
            meeting_id: meeting_id.to_owned(),
            state: LiveState::Starting,
            message: None,
            lines: vec![],
        }));
        let cancel = CancelToken::default();
        let page = Page {
            text: text.clone(),
            events,
        };
        let thread = {
            let (cancel, language) = (cancel.clone(), language.clone());
            std::thread::Builder::new()
                .name("live-transcript".into())
                .spawn(move || {
                    let _room = make_room(&cancel);
                    let session = Listening {
                        providers: &*providers,
                        settings: &settings,
                        language: &language,
                        heard: &heard,
                        page: &page,
                        cancel: &cancel,
                    };
                    session.run();
                })
                .ok()
        };
        let live = Self {
            text,
            cancel,
            thread,
            language,
            preview,
            groups: AtomicUsize::new(1),
        };
        (live, writers)
    }

    pub fn text(&self) -> LiveTranscript {
        lock(&self.text).clone()
    }

    /// Lines from now on are in this language.
    pub fn set_language(&self, language: Option<String>) {
        *lock(&self.language) = language;
    }

    /// Listens to these microphones instead of the ones before.
    pub fn replace_tracks(&self, writers: Vec<Box<dyn BlockWriter>>) -> Vec<Box<dyn BlockWriter>> {
        let group = self.groups.fetch_add(1, Ordering::Relaxed);
        tee(writers, group, &self.preview)
    }

    /// Frees the model and returns what was shown.
    pub fn stop(mut self) -> LiveTranscript {
        self.cancel.cancel();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        let mut text = self.text();
        text.lines.iter_mut().for_each(|l| l.settled = true);
        text
    }
}

/// Everything the preview's own thread works with.
struct Listening<'a> {
    providers: &'a dyn Providers,
    settings: &'a Settings,
    language: &'a Mutex<Option<String>>,
    heard: &'a Receiver<Heard>,
    page: &'a Page,
    cancel: &'a CancelToken,
}

/// Why listening ended without a failure.
struct LanguageChanged;

impl Listening<'_> {
    fn run(&self) {
        let mut listener = Listener::new();
        loop {
            let language = lock(self.language).clone();
            match self.listen(language.clone(), &mut listener) {
                Ok(LanguageChanged) => {}
                Err(_) if self.cancel.is_cancelled() => return,
                Err(e) => {
                    log::warn!("live transcript stopped: {:?}", e.code);
                    let another_language_may_work = e.code == ErrorCode::InvalidInput;
                    self.page.state(LiveState::Off, Some(e.message));
                    if !another_language_may_work || !self.wait_for_other(&language) {
                        return;
                    }
                }
            }
        }
    }

    /// False when the recording ended first.
    fn wait_for_other(&self, language: &Option<String>) -> bool {
        while !self.cancel.is_cancelled() {
            if *lock(self.language) != *language {
                return true;
            }
            // Audio is dropped here, so that it does not pile up.
            let _ = self.heard.recv_timeout(LISTEN_EVERY);
        }
        false
    }

    fn listen(&self, language: Option<String>, listener: &mut Listener) -> Result<LanguageChanged> {
        let Self {
            providers,
            settings,
            heard,
            page,
            cancel,
            ..
        } = *self;
        page.state(LiveState::Starting, None);
        let installed = providers.installed_speech();
        let spoken = language
            .as_ref()
            .map_or(settings.candidate_languages.clone(), |l| vec![l.clone()]);
        let model = quickest(&settings.speech_model, &installed, &spoken);
        if let Some(m) = installed.iter().find(|m| m.id == model) {
            languages::check(m, language.as_deref())?;
        }
        let mut vad = providers.vad()?;
        let mut speech = providers.speech(&model, settings.hardware_acceleration)?;
        listener.language = Languages::new(language.clone(), settings.candidate_languages.clone());
        // Loads both models before saying that words will appear. Unlike
        // `load`, this can be cancelled, so stopping a recording never waits
        // for a large model.
        let silence = [0; SAMPLE_RATE as usize];
        vad.detect(&silence, cancel)?;
        speech.transcribe(&silence, &listener.language.options(), cancel)?;
        page.state(LiveState::On, None);
        let mut models = Models {
            vad: vad.as_mut(),
            speech: speech.as_mut(),
        };
        let result = loop {
            if let Err(e) = cancel.check() {
                break Err(e);
            }
            if *lock(self.language) != language {
                // Finish the sentence in the language it was spoken in.
                listener.settle = true;
                break listener
                    .step(&mut models, page, cancel)
                    .map(|()| LanguageChanged);
            }
            if let Err(e) = self.hear(heard, listener, &mut models) {
                break Err(e);
            }
            // Paused, or no microphone is delivering.
            listener.settle = listener.last_heard.elapsed() > Duration::from_secs(1);
            if let Err(e) = listener.step(&mut models, page, cancel) {
                break Err(e);
            }
            let backlog = listener.mix.ready_ms();
            if backlog > TOO_SLOW_MS {
                break Err(AppError::new(
                    ErrorCode::InvalidState,
                    "Live words stopped because this Mac cannot keep up with the chosen speech model. The recording is not affected.",
                ));
            }
            let state = if backlog > BEHIND_MS + LINE_MS {
                LiveState::Behind
            } else {
                LiveState::On
            };
            page.state(state, None);
        };
        speech.unload();
        vad.unload();
        result
    }

    /// Collects what arrives within one round.
    fn hear(
        &self,
        heard: &Receiver<Heard>,
        listener: &mut Listener,
        models: &mut Models,
    ) -> Result<()> {
        let deadline = Instant::now() + LISTEN_EVERY;
        while let Ok(h) = heard.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            if h.group < listener.group {
                // A microphone the user has just switched away from.
                continue;
            }
            if h.group > listener.group || listener.mix.is_after_gap(h.start_us) {
                listener.settle = true;
                listener.step(models, self.page, self.cancel)?;
                listener.restart();
                listener.group = h.group;
            }
            listener.last_heard = Instant::now();
            listener.mix.add(h.track, h.tracks, h.start_us, &h.samples);
        }
        Ok(())
    }
}

struct Models<'a> {
    vad: &'a mut dyn VoiceActivityProvider,
    speech: &'a mut dyn SpeechToTextProvider,
}

/// Works out the language once per line. A short or unclear one is taken to
/// be in the language heard before: people rarely change it in mid-meeting,
/// and a wrong guess turns plain words into nonsense.
#[derive(Default)]
struct Languages {
    chosen: Option<String>,
    candidates: Vec<String>,
    line: Option<String>,
    before: Option<String>,
    /// What each line sounded like, how sure that was, and its length.
    heard: Vec<(String, f32, i64)>,
}

impl Languages {
    fn new(chosen: Option<String>, candidates: Vec<String>) -> Self {
        Self {
            chosen,
            candidates,
            ..Self::default()
        }
    }

    fn options(&self) -> TranscribeOptions {
        TranscribeOptions {
            language: self.chosen.clone(),
            candidate_languages: self.candidates.clone(),
            draft: false,
        }
    }

    fn of_line(
        &mut self,
        pcm: &[i16],
        speech: &mut dyn SpeechToTextProvider,
        cancel: &CancelToken,
    ) -> Result<TranscribeOptions> {
        let mut options = self.options();
        if options.language.is_some() {
            return Ok(options);
        }
        if self.line.is_none() {
            let span = Span {
                start_ms: 0,
                end_ms: samples_to_ms(pcm.len()),
            };
            let found = speech.detect_language(pcm, &self.candidates, cancel)?;
            let Some(sure) = languages::certain(&[span], &found) else {
                options.language = self.before.clone().or(found.map(|f| f.0));
                return Ok(options);
            };
            self.line = Some(self.settle(sure, &found, span.end_ms, |among| {
                speech.detect_language(pcm, among, cancel)
            })?);
            self.before = self.line.clone();
        }
        options.language = self.line.clone();
        Ok(options)
    }

    /// One line can sound like a language nobody speaks here. Then the likely
    /// one among those spoken so far is taken.
    fn settle(
        &mut self,
        sure: &str,
        found: &Option<(String, f32)>,
        ms: i64,
        detect: impl FnOnce(&[String]) -> Result<Option<(String, f32)>>,
    ) -> Result<String> {
        let probability = found.as_ref().map_or(0.0, |f| f.1);
        self.heard.push((sure.to_owned(), probability, ms));
        let heard: Vec<(&str, f32, i64)> = self
            .heard
            .iter()
            .map(|(l, p, ms)| (l.as_str(), *p, *ms))
            .collect();
        let settled = languages::spoken(&heard).settle(Some(sure), detect)?;
        Ok(settled.map_or_else(|| sure.to_owned(), |f| f.0))
    }
}

/// The chosen model if it is quick enough. Otherwise a quick one that is
/// installed and knows every language that may be spoken: live words matter
/// only while they are current, and the chosen model still makes the final
/// transcript. When any language may be spoken, the chosen model stays,
/// because most quick ones write nonsense for languages they do not know.
fn quickest(chosen: &str, installed: &[ModelDescriptor], languages: &[String]) -> String {
    let knows = |m: &&ModelDescriptor| {
        !languages.is_empty()
            && languages
                .iter()
                .all(|l| languages::check(m, Some(l)).is_ok())
    };
    if installed.iter().any(|m| m.id == chosen && m.live) {
        return chosen.to_owned();
    }
    installed
        .iter()
        .filter(|m| m.live)
        .filter(knows)
        .max_by_key(|m| m.speed)
        .map_or_else(|| chosen.to_owned(), |m| m.id.clone())
}

/// Turns arriving audio into lines.
struct Listener {
    mix: Mix,
    group: usize,
    language: Languages,
    line: u32,
    /// Audio already covered by the unfinished line on screen.
    shown_ms: i64,
    /// How much of the unfinished line the model has been given, if it is one
    /// that follows speech.
    followed_ms: Option<i64>,
    follows: bool,
    /// What it wrote for that line so far.
    draft: Zeroizing<String>,
    last_cost: Duration,
    last_heard: Instant,
    /// Nothing more is coming for now, so what there is becomes final.
    settle: bool,
}

impl Listener {
    fn new() -> Self {
        Self {
            mix: Mix::new(),
            group: 0,
            language: Languages::default(),
            line: 0,
            shown_ms: 0,
            followed_ms: None,
            follows: true,
            draft: Zeroizing::default(),
            last_cost: Duration::ZERO,
            last_heard: Instant::now(),
            settle: false,
        }
    }

    /// Carries on after a gap without keeping silence for it in memory.
    fn restart(&mut self) {
        self.mix = Mix::new();
        self.line += 1;
        self.language.line = None;
        self.shown_ms = 0;
        self.followed_ms = None;
        self.settle = false;
    }

    fn step(&mut self, models: &mut Models, page: &Page, cancel: &CancelToken) -> Result<()> {
        let total = self.mix.ready_ms().min(windows::MAX_WINDOW_MS);
        if total < LEAST_MS {
            return Ok(());
        }
        let pcm = Zeroizing::new(self.mix.samples[..ms_to_samples(total)].to_vec());
        let spans = models.vad.detect(&pcm, cancel)?;
        let (Some(first), Some(last)) = (spans.first(), spans.last()) else {
            // Keep a little in case a word is just starting.
            self.mix.consume(total - LEAST_MS);
            self.shown_ms = 0;
            self.followed_ms = None;
            return Ok(());
        };
        let paused = total - last.end_ms >= PAUSE_MS;
        let settled = paused || total >= LINE_MS || self.settle;
        let end = match (paused, settled) {
            (true, _) => (last.end_ms + 200).min(total),
            (false, true) => samples_to_ms(windows::stretch_end(&spans, &pcm)),
            (false, false) => total,
        };
        let start = (first.start_ms - 200).clamp(0, end);
        if !settled && self.follows {
            let from = self.followed_ms.unwrap_or(start);
            if end <= from {
                return Ok(());
            }
            let new = &pcm[ms_to_samples(from)..ms_to_samples(end)];
            let new_line = self.followed_ms.is_none();
            let options = self.language.options();
            if let Some(text) = models.speech.listen(new, &options, new_line, cancel)? {
                self.followed_ms = Some(end);
                if self.shown_ms > 0 || !text.trim().is_empty() {
                    self.draft = Zeroizing::new(text.trim().to_owned());
                    self.show(first.start_ms, self.draft.to_string(), false, page);
                    self.shown_ms = end;
                }
                return Ok(());
            }
            self.follows = false;
        }
        // An unfinished sentence is only shown while there is time for it.
        let instant = !self.last_cost.is_zero() && self.last_cost < INSTANT;
        let refresh = if self.shown_ms == 0 {
            if instant {
                INSTANT_FIRST_MS
            } else {
                FIRST_MS
            }
        } else {
            REFRESH_MS.max(2 * self.last_cost.as_millis() as i64)
        };
        if !settled && end - self.shown_ms.max(start) < refresh {
            return Ok(());
        }
        let began = Instant::now();
        let phrase = &pcm[ms_to_samples(start)..ms_to_samples(end)];
        let mut options = self.language.of_line(phrase, models.speech, cancel)?;
        options.draft = !settled;
        let said = models.speech.transcribe(phrase, &options, cancel)?;
        self.last_cost = began.elapsed();
        let mut text = said
            .into_iter()
            .filter(|s| !align::is_noise(s))
            .filter_map(legible::keep)
            .map(|s| s.text.trim().to_owned())
            .collect::<Vec<_>>()
            .join(" ");
        let known = self.shown_ms > 0;
        if text.is_empty() && known && self.followed_ms.is_some() {
            // Words that were read once are not taken away again.
            text = self.draft.to_string();
        }
        if known || !text.is_empty() {
            self.show(first.start_ms, text, settled, page);
        }
        if settled {
            self.mix.consume(end);
            self.line += 1;
            self.shown_ms = 0;
            self.followed_ms = None;
            self.language.line = None;
        } else {
            self.shown_ms = end;
        }
        Ok(())
    }

    fn show(&self, start_ms: i64, text: String, settled: bool, page: &Page) {
        page.line(LiveLine {
            id: self.line,
            start_ms: self.mix.start_ms() + start_ms,
            text,
            settled,
        });
    }
}

/// All microphones on one timeline. Mixing them keeps a voice picked up by
/// two microphones from appearing twice.
struct Mix {
    /// Meeting position of `samples[0]`.
    base: Option<i64>,
    samples: Vec<i16>,
    /// Where each track's audio ends.
    ends: Vec<i64>,
}

impl Mix {
    fn new() -> Self {
        Self {
            base: None,
            samples: vec![],
            ends: vec![],
        }
    }

    fn add(&mut self, track: usize, tracks: usize, start_us: i64, pcm: &[i16]) {
        self.ends.resize(tracks, i64::MIN);
        const JITTER: i64 = 800;
        let mut at = start_us * SAMPLE_RATE as i64 / 1_000_000;
        if self.ends[track] != i64::MIN && (at - self.ends[track]).abs() < JITTER {
            at = self.ends[track];
        }
        self.ends[track] = at + pcm.len() as i64;
        let base = *self.base.get_or_insert(at);
        // Audio older than what has been shown is no longer useful.
        let skip = (base - at).clamp(0, pcm.len() as i64) as usize;
        let from = (at.max(base) - base) as usize;
        let pcm = &pcm[skip..];
        if self.samples.len() < from + pcm.len() {
            self.grow(from + pcm.len());
        }
        for (mixed, s) in self.samples[from..].iter_mut().zip(pcm) {
            *mixed = mixed.saturating_add(*s);
        }
    }

    fn is_after_gap(&self, start_us: i64) -> bool {
        const GAP: i64 = 5 * SAMPLE_RATE as i64;
        let at = start_us * SAMPLE_RATE as i64 / 1_000_000;
        self.base
            .is_some_and(|base| at > base + self.samples.len() as i64 + GAP)
    }

    /// Longer, without leaving a copy of the audio behind.
    fn grow(&mut self, len: usize) {
        if len > self.samples.capacity() {
            let mut larger = Vec::with_capacity(len.next_power_of_two());
            larger.extend_from_slice(&self.samples);
            self.samples.zeroize();
            self.samples = larger;
        }
        self.samples.resize(len, 0);
    }

    fn start_ms(&self) -> i64 {
        samples_to_ms(self.base.unwrap_or(0) as usize)
    }

    /// Audio every microphone has delivered. One that has gone quiet, such as
    /// an unplugged one, holds the others up for a second at most.
    fn ready_ms(&self) -> i64 {
        let Some(base) = self.base else { return 0 };
        let last = self.ends.iter().copied().max().unwrap_or(base);
        let first = self.ends.iter().copied().min().unwrap_or(base);
        let ready = first.max(last - SAMPLE_RATE as i64).max(base) - base;
        samples_to_ms((ready as usize).min(self.samples.len()))
    }

    fn consume(&mut self, ms: i64) {
        let n = ms_to_samples(ms).min(self.samples.len());
        let left = self.samples.len() - n;
        self.samples.copy_within(n.., 0);
        self.samples[left..].zeroize();
        self.samples.truncate(left);
        if let Some(base) = &mut self.base {
            *base += n as i64;
        }
    }
}

impl Drop for Mix {
    fn drop(&mut self) {
        self.samples.zeroize();
    }
}

/// What the window shows.
struct Page {
    text: Arc<Mutex<LiveTranscript>>,
    events: Events,
}

impl Page {
    fn state(&self, state: LiveState, message: Option<String>) {
        let mut text = lock(&self.text);
        if text.state == state && text.message == message {
            return;
        }
        text.state = state;
        text.message = message;
        self.send(&text, vec![]);
    }

    /// Replaces the line with the same id. An empty text removes it.
    fn line(&self, line: LiveLine) {
        let mut text = lock(&self.text);
        if text.lines.contains(&line) {
            return;
        }
        text.lines.retain(|l| l.id != line.id);
        if !line.text.is_empty() {
            text.lines.push(line.clone());
        }
        self.send(&text, vec![line]);
    }

    fn send(&self, text: &LiveTranscript, lines: Vec<LiveLine>) {
        (self.events)(Event::Live(LiveTranscript {
            meeting_id: text.meeting_id.clone(),
            state: text.state,
            message: text.message.clone(),
            lines,
        }));
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn microphones_are_mixed_on_the_meeting_timeline() {
        let mut mix = Mix::new();
        mix.add(0, 2, 1_000_000, &[100; 16_000]);
        assert_eq!(mix.ready_ms(), 0, "waits for the second microphone");
        mix.add(1, 2, 1_500_000, &[20; 16_000]);
        assert_eq!((mix.start_ms(), mix.ready_ms()), (1000, 1000));
        assert_eq!(
            (mix.samples[0], mix.samples[8_000], mix.samples[16_000]),
            (100, 120, 20)
        );
        mix.consume(600);
        assert_eq!((mix.start_ms(), mix.ready_ms()), (1600, 400));
    }

    #[test]
    fn a_quick_installed_model_shows_the_words() {
        let model = |id: &str, live, languages: &[&str]| ModelDescriptor {
            id: id.into(),
            name: id.into(),
            version: String::new(),
            purpose: ModelPurpose::SpeechToText,
            runtime: String::new(),
            languages: languages.iter().map(|l| l.to_string()).collect(),
            platforms: vec![],
            memory_bytes: 0,
            gpu: true,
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
            live,
        };
        let installed = [
            model("big", false, &["multilingual"]),
            model("quick", true, &["en", "hi"]),
            model("english", true, &["en"]),
        ];
        let live = |chosen, languages: &[&str]| {
            let languages: Vec<_> = languages.iter().map(|l| l.to_string()).collect();
            quickest(chosen, &installed, &languages)
        };
        assert_eq!(live("big", &["hi"]), "quick");
        assert_eq!(live("big", &["en", "hi"]), "quick");
        assert_eq!(live("big", &["en", "ta"]), "big");
        assert_eq!(live("big", &[]), "big", "anything may be spoken");
        assert_eq!(live("english", &["en"]), "english");
    }

    #[test]
    fn a_silent_microphone_does_not_hold_the_others_up() {
        let mut mix = Mix::new();
        mix.add(1, 2, 0, &[1; 1600]);
        mix.add(0, 2, 0, &[1; 80_000]);
        assert_eq!(mix.ready_ms(), 4000);
    }
}
