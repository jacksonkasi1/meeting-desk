//! Plays the sound of a meeting on the default output: from any place, paused
//! and gone on with, faster or slower at the same pitch.
//!
//! The sound is fetched a tenth of a second at a time. At most
//! [`AHEAD_MS`] of it waits to be played, and nothing while it is paused.

mod deck;
mod output;
mod sound;
mod stretch;
mod tap;

use std::{
    sync::{
        mpsc::{channel, sync_channel, Sender, SyncSender},
        Arc, Mutex, MutexGuard, PoisonError,
    },
    thread::{Builder, JoinHandle},
};

use md_types::{Playback, Result};

use deck::Deck;
pub use output::{Output, Quiet, Speakers};
pub use sound::{Heard, Sound};
pub use tap::Tap;

/// The most sound that is read ahead of what is heard, at the highest speed:
/// the line to the output, the piece being made and the windows of the
/// stretching.
pub const AHEAD_MS: i64 = 2_000;

/// The speeds a person can choose between.
pub const SLOWEST: f32 = 0.5;
pub const FASTEST: f32 = 2.0;

/// Told how far it is, or that nothing is loaded any more.
pub type Listener = Arc<dyn Fn(Option<&Playback>) + Send + Sync>;

/// What to play.
pub struct Start {
    pub meeting_id: String,
    /// Set when it is one passage and not the meeting.
    pub passage_id: Option<String>,
    pub sound: Box<dyn Sound>,
    pub from_ms: i64,
    /// Where it stops, if before the end.
    pub until_ms: Option<i64>,
    pub speed: f32,
}

/// One sound at a time. Dropping it stops playback.
pub struct Player {
    output: Arc<dyn Output>,
    tell: Listener,
    current: Mutex<Option<Loaded>>,
}

struct Loaded {
    meeting_id: String,
    whole: bool,
    orders: Sender<Order>,
    state: Arc<Mutex<Option<Playback>>>,
    thread: JoinHandle<()>,
}

pub(crate) enum Order {
    /// Answers once sound is about to start, or says why it cannot.
    Play(SyncSender<Result<()>>),
    Pause,
    Seek(i64),
    Speed(f32),
    /// Asks whether the sound is still there.
    Check,
    Stop,
}

impl Player {
    pub fn new(tell: Listener) -> Self {
        Self::with_output(Arc::new(Speakers), tell)
    }

    pub fn with_output(output: Arc<dyn Output>, tell: Listener) -> Self {
        Self {
            output,
            tell,
            current: Mutex::default(),
        }
    }

    /// Replaces whatever is loaded. Returns once sound is about to start.
    pub fn play(&self, start: Start) -> Result<Playback> {
        let mut current = self.lock();
        end(current.take());
        let (orders, ordered) = channel();
        let state = Arc::new(Mutex::new(None));
        let (meeting_id, whole) = (start.meeting_id.clone(), start.passage_id.is_none());
        let (output, tell, told) = (self.output.clone(), self.tell.clone(), state.clone());
        // The output lives and dies on one thread, and the sound with it.
        let thread = Builder::new()
            .name("md-audio-playback".into())
            .spawn(move || Deck::new(start, output, tell, told).run(&ordered))
            .map_err(|_| output::unavailable())?;
        let loaded = Loaded {
            meeting_id,
            whole,
            orders,
            state,
            thread,
        };
        match loaded.start() {
            Ok(playback) => {
                *current = Some(loaded);
                Ok(playback)
            }
            Err(error) => {
                end(Some(loaded));
                Err(error)
            }
        }
    }

    /// Goes on with the meeting that is loaded, from another place if wanted.
    /// Nothing when it is not loaded, or only one passage of it.
    pub fn go_on(&self, meeting_id: &str, from_ms: i64, speed: f32) -> Option<Result<Playback>> {
        let current = self.lock();
        let loaded = current
            .as_ref()
            .filter(|l| l.whole && l.meeting_id == meeting_id && !l.thread.is_finished())?;
        loaded.order(Order::Speed(speed));
        loaded.order(Order::Seek(from_ms));
        Some(loaded.start())
    }

    /// Keeps the place. No sound is held while it waits.
    pub fn pause(&self) {
        self.order(Order::Pause);
    }

    pub fn set_speed(&self, speed: f32) {
        self.order(Order::Speed(speed));
    }

    /// Ends it if its sound was taken away.
    pub fn check(&self) {
        self.order(Order::Check);
    }

    /// Silences and wipes the sound before returning.
    pub fn stop(&self) {
        end(self.lock().take());
    }

    /// Ends it if it is of this meeting.
    pub fn stop_meeting(&self, meeting_id: &str) {
        end(self.lock().take_if(|l| l.meeting_id == meeting_id));
    }

    /// What is loaded, as it was last told.
    pub fn state(&self) -> Option<Playback> {
        let current = self.lock();
        let loaded = current.as_ref().filter(|l| !l.thread.is_finished())?;
        loaded.state()
    }

    pub fn is_playing(&self) -> bool {
        self.state().is_some_and(|p| p.playing)
    }

    fn order(&self, order: Order) {
        if let Some(loaded) = self.lock().as_ref() {
            loaded.order(order);
        }
    }

    fn lock(&self) -> MutexGuard<'_, Option<Loaded>> {
        self.current.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Loaded {
    fn order(&self, order: Order) {
        let _ = self.orders.send(order);
    }

    fn start(&self) -> Result<Playback> {
        let (ready, is_ready) = sync_channel(1);
        self.order(Order::Play(ready));
        is_ready.recv().map_err(|_| output::unavailable())??;
        self.state().ok_or_else(output::unavailable)
    }

    fn state(&self) -> Option<Playback> {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.clone()
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.stop();
    }
}

fn end(loaded: Option<Loaded>) {
    if let Some(loaded) = loaded {
        loaded.order(Order::Stop);
        let _ = loaded.thread.join();
    }
}

#[cfg(test)]
mod tests;
