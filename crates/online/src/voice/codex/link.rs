//! The connection itself: sound goes out as fast as it is spoken, and what
//! the service understood comes back in small messages. Its own voice also
//! arrives, and is dropped unheard.

use super::opus::{Encoder, FRAME, FRAME_TICKS};
use super::pace::Pace;
use md_types::*;
use serde_json::Value;
use std::collections::VecDeque;
use std::io::ErrorKind;
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};
use str0m::change::{SdpAnswer, SdpPendingOffer};
use str0m::media::{Direction, Frequency, MediaKind, MediaTime, Mid};
use str0m::net::{Protocol, Receive};
use str0m::{Candidate, Event, Input, Output, Rtc};
use zeroize::Zeroize;

const TICK: Duration = Duration::from_millis(TICK_MS);
const TICK_MS: u64 = 20;
/// Without a word for this long the call ends, as it may use the allowance.
/// Until then the next words are heard at once: to connect takes over a second.
const IDLE: Duration = Duration::from_secs(300);
/// The Mac slept if a moment took this long. The other side has hung up then.
const SLEPT: Duration = Duration::from_secs(5);
/// Sound that waits to be sent.
const MOST_WAITING: usize = 60 * SAMPLE_RATE as usize;
/// What one line may bring.
const MOST_TEXT: usize = 64 << 10;

/// What both sides of the connection see.
#[derive(Default)]
pub struct Wire {
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Default)]
pub struct State {
    pub connected: bool,
    /// Ended, for whatever reason.
    pub over: bool,
    waiting: VecDeque<i16>,
    pace: Pace,
    /// When the last of the sound had been sent.
    pub sent: Option<Instant>,
    /// When the last sound that may be speech was sent, and how long the call
    /// had been going on by then, in ms.
    pub spoke: Option<(Instant, u64)>,
    loudest: f32,
    /// Loud frames in a row, up to now.
    loud: usize,
    frames: u64,
    /// Where in the call the service placed its last word, in ms.
    placed_ms: Option<u64>,
    /// How much later than usual its words arrive.
    late: Duration,
    given: Option<Instant>,
    pub heard: String,
    /// A line has just ended with a word that may not be complete.
    pub cut: bool,
    /// When sound of the next line began to go out.
    pub began: Option<Instant>,
    /// What came of that word since.
    pub rest: String,
    pub last_word: Option<Instant>,
}

impl Drop for State {
    fn drop(&mut self) {
        self.waiting.make_contiguous().zeroize();
        self.heard.zeroize();
        self.rest.zeroize();
    }
}

impl State {
    pub fn waiting_ms(&self) -> u64 {
        self.waiting.len() as u64 * 1000 / u64::from(SAMPLE_RATE)
    }

    /// Whether the last word of what was said has come. A word arrives 1.1 to
    /// 1.25 s after its sound, however long it was quiet since.
    pub fn is_complete(&self) -> bool {
        let Some((spoke, spoke_ms)) = self.spoke else {
            return self.waiting.is_empty();
        };
        if self.speech_waits() {
            return false;
        }
        let Some(word) = self
            .last_word
            .filter(|w| *w >= spoke + FIRST_LAST + self.late)
        else {
            // None may come at all, as after a cough.
            return spoke.elapsed() >= LAST_WORD + self.late
                && self.last_word.is_none_or(|w| w.elapsed() >= NEXT_PIECE);
        };
        // Words are placed about 0.6 s after their sound, the one before the
        // last clearly earlier. Other scripts may come letter by letter.
        let is_last = self.placed_ms.is_some_and(|at| at >= spoke_ms + PLACED_MS);
        let whole = self.rest.is_ascii() && self.heard.is_ascii();
        word.elapsed()
            >= if is_last && whole {
                SAME_TIME
            } else {
                NEXT_PIECE
            }
    }

    fn speech_waits(&self) -> bool {
        let (a, b) = self.waiting.as_slices();
        let mut loud = self.loud;
        a.chunks(FRAME).chain(b.chunks(FRAME)).any(|f| {
            let is_loud = level(f.iter()) > quiet(self.loudest);
            loud = if is_loud { loud + 1 } else { 0 };
            loud >= SPEECH
        })
    }

    /// Notes what is being sent.
    fn sends(&mut self, frame: &[i16]) {
        self.frames += 1;
        let level = level(frame.iter());
        self.loudest = (self.loudest * 0.998).max(level);
        self.loud = if level > quiet(self.loudest) {
            self.loud + 1
        } else {
            0
        };
        if self.loud >= SPEECH {
            self.spoke = Some((Instant::now(), self.frames * TICK_MS));
        }
    }

    #[cfg(test)]
    pub fn set_placed(&mut self, at: u64) {
        self.placed_ms = Some(at);
    }

    /// Notes where a word was placed and how long it took from there.
    fn placed(&mut self, at: Option<u64>) {
        self.placed_ms = at;
        if let Some(at) = at {
            let took = Duration::from_millis((self.frames * TICK_MS).saturating_sub(at));
            self.late = took.saturating_sub(USUAL).min(MOST_LATE);
        }
    }
}

/// The last word never came sooner than this after speech had ended, and
/// hardly ever later than the second.
const FIRST_LAST: Duration = Duration::from_millis(1000);
const LAST_WORD: Duration = Duration::from_millis(1350);
/// The service works in steps of 200 ms.
const NEXT_PIECE: Duration = Duration::from_millis(250);
const SAME_TIME: Duration = Duration::from_millis(60);
const PLACED_MS: u64 = 550;
/// From where a word is placed until it arrives.
const USUAL: Duration = Duration::from_millis(600);
const MOST_LATE: Duration = Duration::from_millis(1000);
/// Of the loudest lately, below which nobody speaks.
const QUIET: f32 = 0.04;
const SILENT: f32 = 30.0;
/// Loud frames that may be speech: 60 ms. The key that ends a dictation makes a
/// shorter sound, and no word comes of it.
const SPEECH: usize = 3;

fn quiet(loudest: f32) -> f32 {
    (loudest * QUIET).max(SILENT)
}

fn level<'a>(samples: impl ExactSizeIterator<Item = &'a i16>) -> f32 {
    let count = samples.len().max(1) as f32;
    (samples.map(|s| f32::from(*s).powi(2)).sum::<f32>() / count).sqrt()
}

/// Pieces of one word follow each other within this. A pause is longer.
const SAME_WORD: Duration = Duration::from_millis(550);

/// Nothing is understood sooner than this after it was sent.
const SOONEST: Duration = Duration::from_millis(500);

impl State {
    /// Words come in pieces, and a new word begins with a space. So a piece
    /// without one still belongs to the line that has ended.
    fn add(&mut self, text: &str) {
        let mut text = text;
        let early = self.began.is_none_or(|b| b.elapsed() < SOONEST);
        if self.cut && early {
            // It cannot be from the next line, so it is a late word.
            self.rest.push_str(text);
            return;
        }
        if self.cut && !text.is_empty() {
            let ends = |c: char| c.is_whitespace();
            let (word, next) = text.split_at(text.find(ends).unwrap_or(text.len()));
            let soon = self.last_word.is_some_and(|l| l.elapsed() < SAME_WORD);
            if continues(word, soon) {
                self.rest.push_str(word);
                text = next;
            }
            self.cut = text.is_empty();
        }
        self.heard.push_str(text);
    }
}

/// Whether this is the end of a word, or of a sentence, that began before.
fn continues(piece: &str, soon: bool) -> bool {
    let Some(first) = piece.chars().next() else {
        return false;
    };
    let sign = matches!(first as u32, 0x900..=0xD7F) && is_sign(first);
    sign || piece.chars().all(|c| ".,;:!?…।".contains(c)) || soon && !first.is_uppercase()
}

/// Vowel signs and the like of the Indian scripts, which are laid out alike.
/// None of them can begin a word.
fn is_sign(c: char) -> bool {
    matches!(c as u32 & 0x7F, 0x01..=0x03 | 0x3C | 0x3E..=0x4D | 0x55..=0x57 | 0x62 | 0x63)
}

impl Wire {
    pub fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// False if there is no room, or nobody who sends it.
    pub fn give(&self, pcm: &[i16]) -> bool {
        let mut state = self.state();
        if state.over || state.waiting.len() + pcm.len() > MOST_WAITING {
            return false;
        }
        if state.began.is_none() && !pcm.is_empty() {
            state.began = Some(Instant::now() + Duration::from_millis(state.waiting_ms()));
        }
        state.waiting.extend(pcm);
        state.given = Some(Instant::now());
        if !pcm.is_empty() {
            state.sent = None;
        }
        true
    }

    /// Until something may have changed, but not for long.
    pub fn wait<'a>(&self, state: MutexGuard<'a, State>) -> MutexGuard<'a, State> {
        self.changed
            .wait_timeout(state, TICK)
            .unwrap_or_else(PoisonError::into_inner)
            .0
    }

    pub fn end(&self) {
        self.state().over = true;
        self.changed.notify_all();
    }

    /// The next 20 ms, silence where there is no sound. None once nobody has
    /// needed this for a while.
    fn frame(&self) -> Option<[i16; FRAME]> {
        let mut state = self.state();
        if state.over || state.given.is_some_and(|g| g.elapsed() > IDLE) {
            return None;
        }
        let State { waiting, pace, .. } = &mut *state;
        pace.catch_up(waiting);
        let ready = state.waiting.len().min(FRAME);
        let mut frame = [0; FRAME];
        for (to, from) in frame.iter_mut().zip(state.waiting.drain(..ready)) {
            *to = from;
        }
        state.sends(&frame);
        if state.waiting.is_empty() && state.sent.is_none() {
            state.sent = Some(Instant::now());
            self.changed.notify_all();
        }
        Some(frame)
    }

    pub fn message(&self, data: &[u8]) {
        let Ok(message) = serde_json::from_slice::<Value>(data) else {
            return;
        };
        if message["type"] != "input_transcript.added" {
            return;
        }
        let Some(text) = message["item"]["text"].as_str() else {
            return;
        };
        let mut state = self.state();
        if state.heard.len() + state.rest.len() + text.len() <= MOST_TEXT {
            state.add(text);
        }
        state.last_word = Some(Instant::now());
        state.placed(message["end_ms"].as_u64());
        self.changed.notify_all();
    }
}

fn no_connection() -> AppError {
    AppError::new(ErrorCode::Network, "Codex's live voice could not connect.").with_action(
        "Check the internet connection. Some company networks block live voice: then choose the speech model on this Mac.",
    )
}

/// Whether this Mac now reaches the internet another way, as after a change of
/// Wi-Fi. A call from `address` is dead then, but would notice it too late.
pub fn has_moved(address: IpAddr) -> bool {
    own_address().is_ok_and(|now| now.ip() != address)
}

/// The address this Mac uses for the internet. Nothing is sent to find out.
fn own_address() -> Result<SocketAddr> {
    if cfg!(test) {
        return Ok(([127, 0, 0, 1], 0).into());
    }
    let probe = UdpSocket::bind("0.0.0.0:0").map_err(|_| no_connection())?;
    // An address reserved for examples: only the way there is looked up.
    probe
        .connect("192.0.2.1:9")
        .and_then(|()| probe.local_addr())
        .map_err(|_| no_connection())
}

pub struct Link {
    rtc: Rtc,
    socket: UdpSocket,
    address: SocketAddr,
    voice: Mid,
    offer: Option<SdpPendingOffer>,
}

impl Link {
    /// The second value is the offer for the other side.
    pub fn prepare() -> Result<(Self, String)> {
        let mut address = own_address()?;
        address.set_port(0);
        let socket = UdpSocket::bind(address).map_err(|_| no_connection())?;
        let address = socket.local_addr().map_err(|_| no_connection())?;
        let mut rtc = Rtc::builder()
            .set_crypto_provider(Arc::new(str0m::crypto::from_feature_flags()))
            .clear_codecs()
            .enable_opus(true, false)
            .build(Instant::now());
        let own = Candidate::host(address, Protocol::Udp).map_err(|_| no_connection())?;
        rtc.add_local_candidate(own);
        let mut changes = rtc.sdp_api();
        let voice = changes.add_media(MediaKind::Audio, Direction::SendRecv, None, None, None);
        changes.add_channel("oai-events".into());
        let (offer, pending) = changes.apply().ok_or_else(no_connection)?;
        let link = Self {
            rtc,
            socket,
            address,
            voice,
            offer: Some(pending),
        };
        Ok((link, offer.to_sdp_string()))
    }

    pub fn address(&self) -> IpAddr {
        self.address.ip()
    }

    pub fn accept(&mut self, answer: &str) -> Result<()> {
        let answer = SdpAnswer::from_sdp_string(answer).map_err(|_| no_connection())?;
        let offer = self.offer.take().ok_or_else(no_connection)?;
        self.rtc
            .sdp_api()
            .accept_answer(offer, answer)
            .map_err(|_| no_connection())
    }

    /// Works until the wire is over, idle, or the connection breaks.
    pub fn run(mut self, wire: &Wire) {
        if self.carry(wire).is_none() {
            log::warn!("the live voice connection broke");
        }
        self.rtc.disconnect();
        wire.end();
    }

    /// None if it broke.
    fn carry(&mut self, wire: &Wire) -> Option<()> {
        let mut encoder = Encoder::new().ok()?;
        let mut buffer = vec![0; 2000];
        let mut next = Instant::now();
        let mut ticks = 0;
        // `Instant` stands still while the Mac sleeps.
        let mut last = SystemTime::now();
        loop {
            let before = std::mem::replace(&mut last, SystemTime::now());
            if last.duration_since(before).is_ok_and(|d| d > SLEPT) {
                return None;
            }
            let wake = self.pump(wire)?;
            let now = Instant::now();
            if wire.state().over {
                return Some(());
            }
            if wire.state().connected && now >= next {
                let Some(mut frame) = wire.frame() else {
                    return Some(());
                };
                let packet = encoder.encode(&frame).ok()?;
                frame.zeroize();
                if let Some(packet) = packet {
                    self.write(ticks, packet)?;
                    ticks += FRAME_TICKS;
                }
                // After a sleep of the Mac nothing is made up for.
                next = (next + TICK).max(now.checked_sub(TICK * 5).unwrap_or(now));
                continue;
            }
            if !wire.state().connected {
                next = now + TICK;
            }
            let wait = wake.min(next).saturating_duration_since(now);
            self.receive(&mut buffer, wait.clamp(Duration::from_millis(1), TICK))?;
            self.rtc.handle_input(Input::Timeout(Instant::now())).ok()?;
        }
    }

    fn write(&mut self, ticks: u64, packet: Vec<u8>) -> Option<()> {
        let writer = self.rtc.writer(self.voice)?;
        let kind = writer.payload_params().next()?.pt();
        let time = MediaTime::new(ticks, Frequency::FORTY_EIGHT_KHZ);
        writer.write(kind, Instant::now(), time, packet).ok()
    }

    /// Sends what is ready and reads what has happened. Returns when it wants
    /// to be called again.
    fn pump(&mut self, wire: &Wire) -> Option<Instant> {
        loop {
            match self.rtc.poll_output().ok()? {
                Output::Timeout(at) => return self.rtc.is_alive().then_some(at),
                Output::Transmit(out) => {
                    // A lost packet is like any other loss on the way.
                    let _ = self.socket.send_to(&out.contents, out.destination);
                }
                Output::Event(Event::Connected) => {
                    wire.state().connected = true;
                    wire.changed.notify_all();
                }
                Output::Event(Event::ChannelData(data)) => wire.message(&data.data),
                Output::Event(Event::Closed) => return None,
                Output::Event(Event::IceConnectionStateChange(state))
                    if state.is_disconnected() =>
                {
                    return None;
                }
                Output::Event(_) => {}
            }
        }
    }

    fn receive(&mut self, buffer: &mut [u8], wait: Duration) -> Option<()> {
        self.socket.set_read_timeout(Some(wait)).ok()?;
        match self.socket.recv_from(buffer) {
            Ok((size, source)) => {
                let Ok(contents) = (&buffer[..size]).try_into() else {
                    return Some(());
                };
                let receive = Receive {
                    proto: Protocol::Udp,
                    source,
                    destination: self.address,
                    contents,
                };
                let input = Input::Receive(Instant::now(), receive);
                if self.rtc.accepts(&input) {
                    self.rtc.handle_input(input).ok()?;
                }
                Some(())
            }
            Err(e) => match e.kind() {
                ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted => Some(()),
                // Nobody listened there yet.
                ErrorKind::ConnectionRefused => Some(()),
                _ => None,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_click_of_a_key_is_no_speech() {
        let mut state = State::default();
        let loud = [6000; FRAME];
        let still = [2; FRAME];
        (0..20).for_each(|_| state.sends(&loud));
        let spoke = state.spoke.unwrap();
        assert_eq!(spoke.1, 20 * TICK_MS);
        (0..30).for_each(|_| state.sends(&still));
        state.waiting.extend([loud, loud, still].concat());
        assert!(!state.speech_waits(), "nothing is waited for");
        (0..2).for_each(|_| state.sends(&loud));
        assert_eq!(state.spoke, Some(spoke));
        state.waiting.extend([loud, loud, loud].concat());
        assert!(state.speech_waits());
        (0..3).for_each(|_| state.sends(&loud));
        assert!(state.spoke.unwrap().1 > spoke.1);
    }

    #[test]
    fn another_way_to_the_internet_is_noticed() {
        assert!(!has_moved([127, 0, 0, 1].into()));
        assert!(has_moved([192, 168, 1, 7].into()));
    }
}
