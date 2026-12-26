//! Words on screen while a recording runs. This is a preview: its speakers
//! are a guess, and the full pass afterwards replaces it. Until then its
//! lines are kept in the encrypted database (`saved.rs`); its audio is held
//! in memory only. It listens to a copy of the audio, so it can never delay or
//! damage the recording itself.

pub mod kept;
pub(crate) mod language;
pub(crate) mod listener;
mod listening;
mod mix;
pub(crate) mod page;
mod parts;
mod saved;
mod sides;
pub(crate) mod speakers;
pub(crate) mod tee;
mod voices;

pub use tee::Track;

use crate::{voice, Events, Providers};
use kept::Kept;
use listening::Listening;
use md_types::*;
use page::Page;
use saved::Saved;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tee::{tee, Heard};

/// About a minute of audio per track in the channel while a model loads.
const CHANNEL_CHUNKS: usize = 4096;

/// How long the last words may take after a recording. A service that had to
/// catch up needs some of it.
const LAST_WORDS: Duration = Duration::from_secs(30);

/// Live words need room for the model beside everyone's other apps.
pub fn supported() -> bool {
    crate::total_memory() >= 16 << 30
}

/// The memory a listener needs, and who else has the same model.
pub trait Room: Send + 'static {
    /// Called before a speech model is loaded. May block until other work has
    /// released its own.
    fn clear(&self, _model: &Choice, _cancel: &CancelToken) {}

    /// Whether nobody else may be giving sound to the same model. One that
    /// follows speech has only one unfinished line.
    fn alone(&self) -> bool {
        true
    }
}

impl Room for () {}

/// A speech model and whether it uses the GPU.
pub type Choice = (String, bool);

pub struct Live {
    text: Arc<Mutex<LiveTranscript>>,
    cancel: CancelToken,
    thread: Option<JoinHandle<()>>,
    language: Arc<Mutex<Option<String>>>,
    preview: SyncSender<Heard>,
    groups: AtomicUsize,
    ending: Arc<AtomicBool>,
    kept: Arc<Mutex<Option<Vec<Kept>>>>,
    /// An online listener writes them, better than this Mac could later.
    keeps: bool,
    saved: Arc<OnceLock<Saved>>,
}

impl Live {
    /// `room` is used on the preview's own thread and dropped when the preview
    /// ends.
    pub fn start(
        meeting_id: &str,
        language: Option<String>,
        tracks: Vec<Track>,
        providers: Arc<dyn Providers>,
        settings: Settings,
        events: Events,
        room: impl Room,
    ) -> (Self, Vec<Box<dyn BlockWriter>>) {
        let (preview, heard) = sync_channel(CHANNEL_CHUNKS);
        let writers = tee(tracks, 0, &preview);
        let language = Arc::new(Mutex::new(language));
        let text = Arc::new(Mutex::new(LiveTranscript {
            meeting_id: meeting_id.to_owned(),
            state: LiveState::Starting,
            message: None,
            lines: vec![],
        }));
        let cancel = CancelToken::default();
        let ending = Arc::new(AtomicBool::new(false));
        let kept = Arc::new(Mutex::new(Some(vec![])));
        let keeps = voice::keeps_live_words(&settings);
        let saved: Arc<OnceLock<Saved>> = Arc::default();
        let page = Page {
            text: text.clone(),
            events,
            kept: kept.clone(),
            saved: saved.clone(),
        };
        let thread = {
            let (cancel, language) = (cancel.clone(), language.clone());
            let ending = ending.clone();
            std::thread::Builder::new()
                .name("live-transcript".into())
                .spawn(move || {
                    let session = Listening {
                        providers: &*providers,
                        settings: &settings,
                        language: &language,
                        heard: &heard,
                        page: &page,
                        room: &room,
                        cancel: &cancel,
                        ending: &ending,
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
            ending,
            kept,
            keeps,
            saved,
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
    pub fn replace_tracks(&self, tracks: Vec<Track>) -> Vec<Box<dyn BlockWriter>> {
        let group = self.groups.fetch_add(1, Ordering::Relaxed);
        tee(tracks, group, &self.preview)
    }

    /// From now on the lines are kept in the database, every few seconds and
    /// when listening ends, until the transcript of the meeting is written.
    pub fn keep_in(&self, store: md_store::Store) {
        let text = self.text();
        let _ = self.saved.set(Saved::new(store, &text.meeting_id, &text));
    }

    /// Writes the lines there are to the database now.
    pub fn save(&self) {
        if let Some(saved) = self.saved.get() {
            saved.save(&self.text);
        }
    }

    /// Whether the finished transcript is made of these words.
    pub fn keeps_words(&self) -> bool {
        self.keeps
    }

    /// What is shown, also while the last words arrive.
    pub fn shown(&self) -> Arc<Mutex<LiveTranscript>> {
        self.text.clone()
    }

    /// Hears the recording to its end and returns every line. Blocks for some
    /// seconds; no sound may follow.
    pub fn finish(mut self) -> Vec<Kept> {
        self.ending.store(true, Ordering::Release);
        let until = Instant::now() + LAST_WORDS;
        if let Some(thread) = self.thread.take() {
            while !thread.is_finished() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(20));
            }
            self.cancel.cancel();
            let _ = thread.join();
        }
        lock(&self.text)
            .lines
            .iter_mut()
            .for_each(|l| l.settled = true);
        self.save();
        lock(&self.kept).take().unwrap_or_default()
    }

    /// Frees the model and returns what was shown.
    pub fn stop(mut self) -> LiveTranscript {
        self.cancel.cancel();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        self.save();
        let mut text = self.text();
        text.lines.iter_mut().for_each(|l| l.settled = true);
        text
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
