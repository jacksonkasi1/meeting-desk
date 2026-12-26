//! Who listens now, a meeting or a dictation, and which speech model that
//! takes. Everybody else stays away from the models meanwhile.

use super::Queue;
use crate::live::{Choice, Room};
use crate::turns::TextRoom;
use crate::voice::is_online;
use md_types::CancelToken;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// Background work begins again this long after a dictation, so that several
/// in a row do not restart it each time.
const REST: Duration = Duration::from_millis(if cfg!(test) { 1_000 } else { 10_000 });
/// How long to wait for models that should be leaving.
const LEAVING: Duration = Duration::from_secs(20);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Meeting,
    Dictation,
}

struct Listener {
    id: u64,
    kind: Kind,
    /// None until it has been chosen.
    model: Option<Choice>,
    /// It needs none of this Mac's models, so work goes on beside it.
    light: bool,
}

/// Locked only for a moment, and never while waiting for the queue.
#[derive(Default)]
pub(super) struct Listeners(Mutex<State>);

#[derive(Default)]
struct State {
    last_id: u64,
    now: Vec<Listener>,
    /// When the last dictation ended.
    dictated: Option<Instant>,
    /// The model that stays loaded for the next dictation.
    kept: Option<Choice>,
    /// Somebody else needs its memory.
    leave: bool,
}

impl Listeners {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn add(&self, kind: Kind, model: Option<Choice>, light: bool) -> u64 {
        let mut state = self.state();
        state.last_id += 1;
        let id = state.last_id;
        let listener = Listener {
            id,
            kind,
            model,
            light,
        };
        state.now.push(listener);
        id
    }

    /// Somebody listens who needs the models to themselves.
    pub fn has_the_models(&self) -> bool {
        self.state().now.iter().any(|l| !l.light)
    }

    /// The same for one kind of listener.
    pub fn takes_the_models(&self, kind: Kind) -> bool {
        let state = self.state();
        state.now.iter().any(|l| l.kind == kind && !l.light)
    }

    /// Whether nobody else uses the model of this one. Everybody has an
    /// online voice for themselves.
    fn shares_none(&self, id: u64) -> bool {
        let state = self.state();
        let apart = |l: &&Listener| l.model.as_ref().is_some_and(|m| is_online(&m.0));
        let own = state.now.iter().find(|l| l.id == id);
        own.as_ref().is_some_and(apart) || state.now.iter().all(|l| l.id == id || apart(&l))
    }

    pub fn has(&self, kind: Kind) -> bool {
        self.state().now.iter().any(|l| l.kind == kind)
    }

    /// The last dictation is so recent that another may follow.
    pub fn rests(&self) -> bool {
        self.state().dictated.is_some_and(|at| at.elapsed() < REST)
    }

    /// Whether this idle model takes the place of the one listeners want.
    pub fn need_other_than(&self, model: &Choice) -> bool {
        let state = self.state();
        let mut wanted = state.now.iter().filter_map(|l| l.model.as_ref());
        wanted.any(|m| m != model)
    }

    pub fn is_keeping(&self) -> bool {
        self.state().kept.is_some()
    }

    pub fn release_kept(&self) {
        let mut state = self.state();
        state.leave = state.kept.is_some();
    }

    /// Asks a kept model to leave unless it is this one. True when it is gone.
    fn only_keeps(&self, model: &Choice) -> bool {
        let mut state = self.state();
        let other = state.kept.as_ref().is_some_and(|k| k != model);
        state.leave |= other;
        !other
    }
}

impl super::Inner {
    fn recall_text(&self, kind: Kind) {
        match kind {
            Kind::Meeting => self.text.recall(),
            Kind::Dictation => self.text.make_way_for_dictation(),
        }
    }
}

impl Queue {
    pub fn is_dictating(&self) -> bool {
        self.0.listeners.has(Kind::Dictation)
    }

    /// Whether another dictation may follow the last one soon.
    pub fn rests(&self) -> bool {
        self.0.listeners.rests()
    }

    /// Room for the text model to tidy a dictation. `beside` when the speech
    /// model may stay in memory: then it can be loaded while a person still
    /// speaks. Otherwise the speech model leaves once they have finished.
    pub fn tidy_room(&self, beside: bool) -> Option<TextRoom> {
        let running = self.0.running();
        let busy = !running.is_empty()
            || self.is_recording()
            || self.is_stopping()
            || self.0.text.is_trying()
            || self.0.text.is_held()
            || !beside && self.is_dictating();
        if busy {
            return None;
        }
        if beside {
            self.0.text.take_shared();
        } else if self.0.is_holding() {
            self.0.text.want(true);
            self.wake();
            return None;
        } else {
            self.0.text.take();
        }
        drop(running);
        Some(TextRoom(self.clone()))
    }

    /// No work starts from now until the returned value is dropped.
    pub fn reserve_for_live(&self) -> LiveRoom {
        self.reserve(Kind::Meeting, None, false)
    }

    /// The same for a dictation. A `light` one is heard by a service and
    /// tidied by nobody, so it needs no model of this Mac: meetings go on
    /// being written beside it, and none is put back in the queue for it.
    pub fn reserve_for_dictation(&self, model: Choice, light: bool) -> LiveRoom {
        self.reserve(Kind::Dictation, Some(model), light)
    }

    fn reserve(&self, kind: Kind, model: Option<Choice>, light: bool) -> LiveRoom {
        // The same lock as in `set_recording`, for the same reason.
        let running = self.0.running();
        let id = self.0.listeners.add(kind, model, light);
        if !light {
            self.0.recall_text(kind);
        }
        drop(running);
        self.wake();
        LiveRoom {
            queue: self.clone(),
            id,
            kind,
            light,
        }
    }

    /// The model of the meeting being recorded, once it is chosen.
    pub fn meeting_model(&self) -> Option<Choice> {
        let state = self.0.listeners.state();
        let meeting = state.now.iter().find(|l| l.kind == Kind::Meeting)?;
        meeting.model.clone()
    }

    /// Says which model stays loaded after a dictation, if any.
    pub fn keep(&self, model: Option<Choice>) {
        let mut state = self.0.listeners.state();
        state.kept = model;
        state.leave = false;
        drop(state);
        self.wake();
    }

    pub fn kept_must_leave(&self) -> bool {
        self.0.listeners.state().leave || self.0.text.is_wanted() || self.is_stopping()
    }
}

/// Held by whoever listens and needs the models to itself.
pub struct LiveRoom {
    queue: Queue,
    id: u64,
    kind: Kind,
    light: bool,
}

impl LiveRoom {
    /// Whether everything that is loaded, or about to be, is this model.
    fn is_clear(&self, model: &Choice) -> bool {
        let inner = &self.queue.0;
        let others = inner.holding().iter().flatten().any(|m| m != model);
        // Not `&&`: each of them is asked to leave.
        inner.listeners.only_keeps(model) & !others & !self.text_is_in_the_way()
    }

    fn text_is_in_the_way(&self) -> bool {
        let text = &self.queue.0.text;
        match self.kind {
            Kind::Meeting => text.is_held(),
            Kind::Dictation => text.is_in_the_way_of_dictation(),
        }
    }

    /// A dictation goes on with its own model while a meeting starts.
    fn waits_for_dictation(&self, model: &Choice) -> bool {
        let state = self.queue.0.listeners.state();
        let mut dictations = state.now.iter().filter(|l| l.kind == Kind::Dictation);
        self.kind == Kind::Meeting
            && dictations.any(|l| l.model.as_ref().is_some_and(|m| m != model))
    }
}

impl Room for LiveRoom {
    /// Puts running work back in the queue and waits until its model is
    /// unloaded, unless it is the same. Checkpoints keep everything already
    /// done.
    fn clear(&self, model: &Choice, cancel: &CancelToken) {
        let inner = &self.queue.0;
        let mut state = inner.listeners.state();
        if let Some(own) = state.now.iter_mut().find(|l| l.id == self.id) {
            own.model = Some(model.clone());
        }
        drop(state);
        if self.light {
            // Nothing of this Mac is needed, so nothing has to leave.
            return;
        }
        let mut deadline = Instant::now() + LEAVING;
        while !cancel.is_cancelled() {
            let running = inner.running();
            for (job, (_, token)) in running.iter() {
                // One the user has cancelled stays cancelled.
                if !token.is_cancelled() {
                    inner.gave_way().insert(job.clone());
                    token.cancel();
                }
            }
            inner.recall_text(self.kind);
            if self.waits_for_dictation(model) {
                deadline = Instant::now() + LEAVING;
            } else if running.is_empty() && self.is_clear(model) || Instant::now() >= deadline {
                return;
            }
            inner.wake.notify_all();
            drop(inner.wake.wait_timeout(running, Duration::from_millis(100)));
        }
    }

    fn alone(&self) -> bool {
        self.queue.0.listeners.shares_none(self.id)
    }
}

impl Drop for LiveRoom {
    fn drop(&mut self) {
        let mut state = self.queue.0.listeners.state();
        state.now.retain(|l| l.id != self.id);
        // Nothing waited for a light one, so nothing rests after it.
        if self.kind == Kind::Dictation && !self.light {
            state.dictated = Some(Instant::now());
        }
        drop(state);
        self.queue.wake();
    }
}
