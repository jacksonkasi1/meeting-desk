//! The thread that owns one sound while it is loaded: it reads a little
//! ahead, changes the speed, and keeps the output fed.

use std::{
    any::Any,
    sync::{
        atomic::Ordering,
        mpsc::{
            channel, sync_channel, Receiver, RecvTimeoutError, Sender, SyncSender, TrySendError,
        },
        Arc, Mutex, PoisonError,
    },
    time::{Duration, Instant},
};

use md_types::{Playback, Result, SAMPLE_RATE};
use zeroize::Zeroizing;

use super::{
    output::Output,
    sound::{Heard, Sound},
    stretch::{Stretch, PADDING},
    tap::{Chunk, Shared, Signal, Tap},
    Listener, Order, Start, FASTEST, SLOWEST,
};

/// A tenth of a second: how much is read and sent at a time.
const PIECE: usize = SAMPLE_RATE as usize / 10;
/// Pieces waiting for the output. With the one in the making and the one
/// being played, that is at most 0.7 s of what is heard.
const WAITING: usize = 5;
/// How long it sleeps when the output has enough.
const NAP: Duration = Duration::from_millis(20);
/// How often the place is told while it plays.
const TOLD_EVERY: Duration = Duration::from_millis(250);

pub(super) struct Deck {
    meeting_id: String,
    passage_id: Option<String>,
    sound: Box<dyn Sound>,
    output: Arc<dyn Output>,
    tell: Listener,
    state: Arc<Mutex<Option<Playback>>>,
    shared: Arc<Shared>,
    /// Where it stops, in samples.
    end: usize,
    /// The next sample to read.
    at: usize,
    /// The place while nothing has been heard of this run yet.
    base: usize,
    speed: f32,
    run: u64,
    line: Option<Line>,
    /// A piece the output had no room for yet.
    waiting: Option<Chunk>,
    stretch: Option<Stretching>,
    sent_last: bool,
    ended: bool,
    holes: bool,
    gone: bool,
    told: Instant,
}

/// The way to the output. Dropping it silences it and wipes what waited.
struct Line {
    chunks: SyncSender<Chunk>,
    _output: Box<dyn Any>,
}

struct Stretching {
    stretch: Stretch,
    /// The place in the sound where it began.
    origin: usize,
    padded: bool,
}

fn samples(ms: i64) -> usize {
    ms.max(0) as usize * SAMPLE_RATE as usize / 1000
}

fn ms(samples: usize) -> i64 {
    samples as i64 * 1000 / i64::from(SAMPLE_RATE)
}

impl Deck {
    pub fn new(
        start: Start,
        output: Arc<dyn Output>,
        tell: Listener,
        state: Arc<Mutex<Option<Playback>>>,
    ) -> Self {
        let length = start.sound.len();
        let end = start
            .until_ms
            .map_or(length, |until| samples(until).min(length));
        let at = samples(start.from_ms).min(end);
        Self {
            meeting_id: start.meeting_id,
            passage_id: start.passage_id,
            sound: start.sound,
            output,
            tell,
            state,
            shared: Arc::new(Shared {
                run: 1.into(),
                ..Shared::default()
            }),
            end,
            at,
            base: at,
            speed: start.speed.clamp(SLOWEST, FASTEST),
            // Not the run the output starts with, of which nothing was heard.
            run: 1,
            line: None,
            waiting: None,
            stretch: None,
            sent_last: false,
            ended: false,
            holes: false,
            gone: false,
            told: Instant::now(),
        }
    }

    pub fn run(mut self, orders: &Receiver<Order>) {
        let (signal, signals) = channel();
        self.note();
        while !self.gone {
            let order = if self.line.is_none() {
                orders.recv().map_err(|_| RecvTimeoutError::Disconnected)
            } else if self.feed() {
                orders.try_recv().map_err(|_| RecvTimeoutError::Timeout)
            } else {
                orders.recv_timeout(NAP)
            };
            match order {
                Ok(Order::Stop) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(order) => self.obey(order, &signal),
                Err(RecvTimeoutError::Timeout) => {}
            }
            for signal in signals.try_iter() {
                self.heed(&signal);
            }
            if self.line.is_some() && self.told.elapsed() >= TOLD_EVERY {
                self.say();
            }
        }
        self.line = None;
        self.waiting = None;
        *self.state.lock().unwrap_or_else(PoisonError::into_inner) = None;
        (self.tell)(None);
    }

    fn obey(&mut self, order: Order, signal: &Sender<Signal>) {
        match order {
            Order::Play(ready) => {
                let _ = ready.send(self.open(signal));
            }
            Order::Pause if self.line.is_some() => self.hold(false),
            Order::Seek(to) => {
                let to = samples(to).min(self.end);
                if to != self.place() || self.ended {
                    self.jump(to);
                    self.ended = false;
                    self.say();
                }
            }
            Order::Speed(speed) => {
                let speed = speed.clamp(SLOWEST, FASTEST);
                if speed != self.speed {
                    self.jump(self.place());
                    self.speed = speed;
                    self.say();
                }
            }
            Order::Check => self.gone = !self.sound.there(),
            Order::Pause | Order::Stop => {}
        }
    }

    fn heed(&mut self, signal: &Signal) {
        match *signal {
            Signal::Drained(run) if run == self.run && self.line.is_some() => {
                self.jump(self.end);
                self.hold(true);
            }
            Signal::Lost if self.line.is_some() => self.hold(false),
            _ => {}
        }
    }

    fn open(&mut self, signal: &Sender<Signal>) -> Result<()> {
        if self.line.is_none() {
            // A meeting that was heard to its end starts again.
            if self.at >= self.end && self.passage_id.is_none() {
                self.jump(0);
            }
            let (chunks, waiting) = sync_channel(WAITING);
            let tap = Tap::new(waiting, self.shared.clone(), signal.clone());
            let output = self.output.open(tap)?;
            (self.ended, self.line) = (
                false,
                Some(Line {
                    chunks,
                    _output: output,
                }),
            );
        }
        self.say();
        Ok(())
    }

    /// Stops the sound where it is and lets go of all of it.
    fn hold(&mut self, ended: bool) {
        let place = self.place();
        self.line = None;
        self.jump(place);
        self.sound.rest();
        self.ended = ended;
        self.say();
    }

    /// Goes on from another place. What was on its way out is thrown away.
    fn jump(&mut self, to: usize) {
        self.run += 1;
        self.shared.run.store(self.run, Ordering::Release);
        (self.at, self.base) = (to, to);
        (self.waiting, self.stretch, self.sent_last) = (None, None, false);
    }

    /// The place that is heard now.
    fn place(&self) -> usize {
        let heard = self.shared.heard.load(Ordering::Acquire);
        if self.shared.heard_run.load(Ordering::Acquire) == self.run {
            heard.min(self.end)
        } else {
            self.base
        }
    }

    /// Sends what the output has room for. False when it has enough.
    fn feed(&mut self) -> bool {
        if self.waiting.is_none() && !self.sent_last {
            self.waiting = Some(self.piece());
        }
        let (Some(chunk), Some(line)) = (self.waiting.take(), self.line.as_ref()) else {
            return false;
        };
        let last = chunk.last;
        match line.chunks.try_send(chunk) {
            Ok(()) => {
                self.sent_last = last;
                !last
            }
            Err(TrySendError::Full(chunk)) => {
                self.waiting = Some(chunk);
                false
            }
            Err(TrySendError::Disconnected(_)) => false,
        }
    }

    /// The next tenth of a second or so, at the speed that is set.
    fn piece(&mut self) -> Chunk {
        let (start, samples, last) = if self.speed == 1.0 {
            let start = self.at;
            let samples = self.read(PIECE);
            (start, samples, self.at >= self.end)
        } else {
            self.stretched()
        };
        Chunk {
            samples,
            start,
            step: self.speed,
            run: self.run,
            last,
        }
    }

    fn read(&mut self, most: usize) -> Zeroizing<Vec<i16>> {
        let mut samples = Zeroizing::new(vec![0; most.min(self.end - self.at)]);
        match self.sound.read(self.at, &mut samples) {
            Heard::Whole => {}
            Heard::Holes if self.holes => {}
            Heard::Holes => {
                self.holes = true;
                self.say();
            }
            Heard::Gone => self.gone = true,
        }
        self.at += samples.len();
        samples
    }

    fn stretched(&mut self) -> (usize, Zeroizing<Vec<i16>>, bool) {
        let mut out = Zeroizing::new(Vec::with_capacity(PIECE + PADDING));
        let mut start = None;
        let origin = self.stretch.as_ref().map_or(self.at, |s| s.origin);
        let mut stretching = self.stretch.take().unwrap_or_else(|| Stretching {
            stretch: Stretch::new(self.speed),
            origin,
            padded: false,
        });
        let last = loop {
            if out.len() >= PIECE {
                break false;
            }
            if let Some(place) = stretching.stretch.pull(&mut out) {
                start.get_or_insert(origin + place);
            } else if self.at < self.end {
                let more = self.read(PIECE);
                stretching.stretch.push(&more);
            } else if !stretching.padded {
                // So that the windows over the last samples are played too.
                stretching.stretch.push(&[0; PADDING]);
                stretching.padded = true;
            } else {
                break true;
            }
        };
        self.stretch = Some(stretching);
        (start.unwrap_or(self.end).min(self.end), out, last)
    }

    /// Tells the listener where it is.
    fn say(&mut self) {
        self.note();
        self.told = Instant::now();
        let state = self
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        (self.tell)(state.as_ref());
    }

    fn note(&mut self) {
        let playback = Playback {
            meeting_id: self.meeting_id.clone(),
            passage_id: self.passage_id.clone(),
            playing: self.line.is_some(),
            position_ms: ms(self.place()),
            duration_ms: ms(self.sound.len()),
            speed: self.speed,
            ended: self.ended,
            holes: self.holes,
        };
        *self.state.lock().unwrap_or_else(PoisonError::into_inner) = Some(playback);
    }
}
