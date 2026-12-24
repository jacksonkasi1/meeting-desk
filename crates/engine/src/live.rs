//! Words on screen while a recording runs. This is a preview: it is held in
//! memory only, its speakers are a guess, and the full pass afterwards
//! replaces it. It listens to a copy of the audio, so it can never delay or
//! damage the recording itself.

mod language;
mod listener;
mod listening;
mod mix;
mod page;
mod parts;
mod sides;
mod speakers;
mod tee;
mod voices;

pub use tee::Track;

use crate::{Events, Providers};
use listening::Listening;
use md_types::*;
use page::Page;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use tee::{tee, Heard};

/// About a minute of audio per track in the channel while a model loads.
const CHANNEL_CHUNKS: usize = 4096;

/// Live words need room for the model beside everyone's other apps.
pub fn supported() -> bool {
    crate::total_memory() >= 16 << 30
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
        tracks: Vec<Track>,
        providers: Arc<dyn Providers>,
        settings: Settings,
        events: Events,
        make_room: impl FnOnce(&CancelToken) -> R + Send + 'static,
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
    pub fn replace_tracks(&self, tracks: Vec<Track>) -> Vec<Box<dyn BlockWriter>> {
        let group = self.groups.fetch_add(1, Ordering::Relaxed);
        tee(tracks, group, &self.preview)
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

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
