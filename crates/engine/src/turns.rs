//! Keeps the model that writes text and the speech models out of memory at
//! the same time. Recordings, live words and transcriptions go first.

use crate::queue::Queue;
use md_types::CancelToken;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

#[derive(Default)]
pub(crate) struct TextTurn {
    state: Mutex<State>,
    /// The writer waits for idle speech models to be unloaded.
    wanted: AtomicBool,
    /// A model is about to be tried, so the writer stays away.
    trying: AtomicBool,
}

#[derive(Default)]
struct State {
    /// The text model is, or may be, loaded.
    held: bool,
    /// Someone more urgent needs the memory.
    recalled: bool,
    /// It fits beside the speech model of a dictation and stays through one.
    shared: bool,
    cancel: Option<CancelToken>,
}

impl TextTurn {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn is_held(&self) -> bool {
        self.state().held
    }

    #[cfg(test)]
    pub fn is_recalled(&self) -> bool {
        self.state().recalled
    }

    pub fn is_wanted(&self) -> bool {
        self.wanted.load(Ordering::Acquire) || self.is_trying()
    }

    pub fn is_trying(&self) -> bool {
        self.trying.load(Ordering::Acquire)
    }

    pub fn want(&self, wanted: bool) {
        self.wanted.store(wanted, Ordering::Release);
    }

    pub fn take(&self) {
        self.hold(false);
    }

    pub fn take_shared(&self) {
        self.hold(true);
    }

    /// Whether a dictation has to wait until it has left.
    pub fn is_in_the_way_of_dictation(&self) -> bool {
        let state = self.state();
        state.held && !state.shared
    }

    /// For a dictation: only the work ends if the model may stay.
    pub fn make_way_for_dictation(&self) {
        let state = self.state();
        if !state.shared {
            drop(state);
            return self.recall();
        }
        if let Some(cancel) = &state.cancel {
            cancel.cancel();
        }
    }

    fn hold(&self, shared: bool) {
        *self.state() = State {
            held: true,
            shared,
            ..State::default()
        };
        self.want(false);
    }

    /// Stops what is being written and has the model unloaded. The work stays
    /// in the queue.
    pub fn recall(&self) {
        let mut state = self.state();
        state.recalled |= state.held;
        if let Some(cancel) = &state.cancel {
            cancel.cancel();
        }
    }
}

/// Keeps the writer away while a model is tried. Try one at a time.
pub(crate) struct Trying(Queue);

impl Trying {
    /// None when another model is being tried.
    pub fn start(queue: &Queue) -> Option<Self> {
        let free = !queue.text_turn().trying.swap(true, Ordering::AcqRel);
        free.then(|| Self(queue.clone()))
    }
}

impl Drop for Trying {
    fn drop(&mut self) {
        self.0.text_turn().trying.store(false, Ordering::Release);
        self.0.wake();
    }
}

/// Held for as long as the text model may be loaded.
pub(crate) struct TextRoom(pub(crate) Queue);

impl TextRoom {
    /// For one piece of work. None when the room has to be given back first.
    pub fn begin(&self) -> Option<CancelToken> {
        let mut state = self.0.text_turn().state();
        if state.recalled {
            return None;
        }
        let cancel = CancelToken::default();
        state.cancel = Some(cancel.clone());
        Some(cancel)
    }

    pub fn is_recalled(&self) -> bool {
        self.0.text_turn().state().recalled
    }
}

impl Drop for TextRoom {
    fn drop(&mut self) {
        *self.0.text_turn().state() = State::default();
        self.0.wake();
    }
}
