//! One dictation, as seen by whoever starts, finishes or cancels it and by the
//! thread that listens.

use super::sound::Microphone;
use super::words::{DictationEvent, Words};
use crate::Events;
use md_types::*;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Instant;
use zeroize::Zeroizing;

pub(super) struct Run {
    pub words: Arc<Words>,
    state: Mutex<State>,
    changed: Condvar,
    cancel: CancelToken,
}

struct State {
    microphone: Place,
    /// Somebody waits for the text.
    finishing: bool,
    ended: Option<Result<()>>,
    /// `Ended` was sent.
    told: bool,
}

enum Place {
    Opening,
    Open(#[allow(dead_code, reason = "dropping it closes it")] Microphone),
    Closed,
}

impl Run {
    pub fn new(events: Events, show_words: bool) -> Self {
        Self {
            words: Arc::new(Words::new(events, show_words)),
            state: Mutex::new(State {
                microphone: Place::Opening,
                finishing: false,
                ended: None,
                told: false,
            }),
            changed: Condvar::new(),
            cancel: CancelToken::default(),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Hands over the microphone. False if it is not wanted any more.
    pub fn opened(&self, microphone: Microphone) -> bool {
        let mut state = self.state();
        if matches!(state.microphone, Place::Closed) {
            // Closing takes a moment, during which nobody should wait.
            drop(state);
            drop(microphone);
            return false;
        }
        state.microphone = Place::Open(microphone);
        true
    }

    /// At once, even while a model is loading. All it has heard has been
    /// passed on when this returns.
    pub fn close_microphone(&self) {
        let before = std::mem::replace(&mut self.state().microphone, Place::Closed);
        drop(before);
    }

    pub fn has_ended(&self) -> bool {
        self.state().ended.is_some()
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.is_cancelled()
    }

    pub fn check(&self) -> Result<()> {
        self.cancel.check()
    }

    /// False if there is nothing left to wait for.
    pub fn ask_to_finish(&self) -> bool {
        let mut state = self.state();
        state.finishing = true;
        state.ended.is_none()
    }

    /// How it ended, or None if it has not by then.
    pub fn wait(&self, until: Instant) -> Option<Result<()>> {
        let left = until.saturating_duration_since(Instant::now());
        let state = self.state();
        let (state, _) = self
            .changed
            .wait_timeout_while(state, left, |s| s.ended.is_none())
            .unwrap_or_else(PoisonError::into_inner);
        state.ended.clone()
    }

    /// Called once by the thread that listens.
    pub fn end(&self, result: Result<()>) {
        let mut state = self.state();
        if state.ended.is_some() {
            return;
        }
        state.ended = Some(result.clone());
        state.told = !state.finishing;
        let by_itself = state.told;
        drop(state);
        self.changed.notify_all();
        if by_itself {
            self.words.send(DictationEvent::Ended(result.err()));
        }
    }

    /// The words, for whoever finishes. An error does not take away what was
    /// understood before it: then it is sent as an event, unless it was.
    pub fn collect(&self, ended: Result<()>) -> Result<Zeroizing<String>> {
        let text = self.words.all();
        let mut state = self.state();
        let late = state.ended.replace(ended.clone()).is_none();
        let told = std::mem::replace(&mut state.told, true);
        drop(state);
        if late {
            // Too slow. The thread goes on until its model is loaded, which
            // the next dictation needs, but nobody hears of it.
            self.cancel.cancel();
        }
        if let Err(e) = ended {
            if text.is_empty() || e.code == ErrorCode::Cancelled {
                self.words.hush();
                return Err(e);
            }
            if !told {
                self.words.send(DictationEvent::Ended(Some(e)));
            }
        }
        self.words.hush();
        self.words.forget();
        Ok(text)
    }

    pub fn cancel(&self) {
        self.cancel.cancel();
        self.words.hush();
        self.words.forget();
        self.state().ended = Some(Err(AppError::cancelled()));
        self.changed.notify_all();
        self.close_microphone();
    }
}
