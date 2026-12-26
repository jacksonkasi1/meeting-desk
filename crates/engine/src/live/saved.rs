//! Keeps the lines of a recording in the encrypted database while it runs,
//! so that they outlast the recording, the app and a transcription that
//! fails. Only what has changed is written, every few seconds.

use super::lock;
use md_store::Store;
use md_types::{LiveLine, LiveTranscript};
use std::collections::BTreeSet;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How much may be lost if the app ends without warning.
const EVERY: Duration = Duration::from_secs(if cfg!(test) { 0 } else { 5 });

pub struct Saved {
    store: Store,
    meeting: String,
    /// Added to each line's id: a meeting that is recorded further may still
    /// have the lines of the part before.
    base: u32,
    state: Mutex<State>,
}

struct State {
    /// Lines to write. Never more than the lines there are.
    changed: BTreeSet<u32>,
    last: Instant,
}

impl Saved {
    pub fn new(store: Store, meeting: &str, so_far: &LiveTranscript) -> Self {
        let base = store.next_live_line(meeting).unwrap_or_else(|e| {
            log::warn!("earlier live words could not be read: {:?}", e.code);
            0
        });
        Self {
            store,
            meeting: meeting.to_owned(),
            base,
            state: Mutex::new(State {
                changed: so_far.lines.iter().map(|l| l.id).collect(),
                last: Instant::now(),
            }),
        }
    }

    /// These are new, have changed or are gone. Returns at once.
    pub fn note(&self, lines: &[LiveLine]) {
        lock(&self.state).changed.extend(lines.iter().map(|l| l.id));
    }

    /// Writes what has changed, if it is time. Not to be called by whoever
    /// holds `text`.
    pub fn save_if_due(&self, text: &Mutex<LiveTranscript>) {
        let state = lock(&self.state);
        let due = !state.changed.is_empty() && state.last.elapsed() >= EVERY;
        drop(state);
        if due {
            self.save(text);
        }
    }

    /// Writes what has changed, now. A failure is tried again next time: the
    /// recording itself never depends on this.
    pub fn save(&self, text: &Mutex<LiveTranscript>) {
        let changed = {
            let mut state = lock(&self.state);
            state.last = Instant::now();
            std::mem::take(&mut state.changed)
        };
        if changed.is_empty() {
            return;
        }
        let lines: Vec<LiveLine> = {
            let text = lock(text);
            let now = |id: &u32| text.lines.iter().rev().find(|l| l.id == *id).cloned();
            let gone = |id: &u32| LiveLine {
                id: *id,
                start_ms: 0,
                text: String::new(),
                settled: true,
                speaker: None,
            };
            changed
                .iter()
                .map(|id| now(id).unwrap_or_else(|| gone(id)))
                .collect()
        };
        let lines: Vec<LiveLine> = lines
            .into_iter()
            .map(|l| LiveLine {
                id: l.id + self.base,
                ..l
            })
            .collect();
        if let Err(e) = self.store.save_live_words(&self.meeting, &lines) {
            log::warn!("live words could not be saved: {:?}", e.code);
            lock(&self.state).changed.extend(changed);
        }
    }
}
