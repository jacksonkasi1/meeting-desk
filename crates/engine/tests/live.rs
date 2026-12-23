//! The live preview with fake models: "speech" is a tone, as in `support`.

#[allow(dead_code)]
mod support;

use md_engine::live::Live;
use md_engine::Event;
use md_types::*;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use support::*;

struct Discard;

impl BlockWriter for Discard {
    fn write(&mut self, _: PcmBlock) -> Result<()> {
        Ok(())
    }
}

struct Room {
    bench: Bench,
    live: Live,
    writer: Box<dyn BlockWriter>,
    events: Arc<Mutex<Vec<LiveTranscript>>>,
    at_ms: i64,
}

impl Room {
    fn open() -> Self {
        let bench = Bench::new();
        let events: Arc<Mutex<Vec<LiveTranscript>>> = Arc::default();
        let seen = events.clone();
        let (live, mut writers) = Live::start(
            "m1",
            None,
            vec![Box::new(Discard)],
            Arc::new(FakeProviders(bench.fakes.clone())),
            Settings::default(),
            Arc::new(move |e| {
                if let Event::Live(t) = e {
                    seen.lock().unwrap().push(t);
                }
            }),
            |_| (),
        );
        let writer = writers.remove(0);
        Self {
            bench,
            live,
            writer,
            events,
            at_ms: 0,
        }
    }

    /// Delivers audio as fast as the machine allows.
    fn hear(&mut self, ms: u32, level: i16) {
        for _ in 0..ms / 100 {
            self.writer.preview(self.at_ms * 1000, &[level; 1600]);
            self.at_ms += 100;
        }
    }

    fn wait(&self, what: &str, done: impl Fn(&LiveTranscript) -> bool) -> LiveTranscript {
        let end = Instant::now() + Duration::from_secs(5);
        loop {
            let text = self.live.text();
            if done(&text) {
                return text;
            }
            assert!(Instant::now() < end, "{what}: {text:?}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

#[test]
fn sentences_appear_while_spoken_and_settle_after_a_pause() {
    let mut room = Room::open();
    room.hear(1000, 0);
    room.hear(3000, 20_000);
    let text = room.wait("unfinished line", |t| t.lines.len() == 1);
    assert!(!text.lines[0].settled);
    assert_eq!(text.lines[0].start_ms, 1000);

    room.hear(1000, 0);
    room.wait("settled line", |t| t.lines.iter().any(|l| l.settled));
    room.hear(2000, 5_000);
    room.hear(1000, 0);
    let text = room.wait("second line", |t| {
        t.lines.len() == 2 && t.lines.iter().all(|l| l.settled)
    });
    assert_eq!(text.lines[0].text, "voice0 speaks.");
    assert_eq!(text.lines[1].text, "voice1 speaks.");
    assert!((text.lines[1].start_ms - 5000).abs() <= 100, "{text:?}");
    let events = room.events.lock().unwrap();
    assert!(
        events.iter().all(|e| e.lines.len() <= 1),
        "only changes are sent"
    );
}

#[test]
fn long_speech_without_a_pause_is_shown_and_memory_stays_bounded() {
    let mut room = Room::open();
    room.hear(60_000, 20_000);
    room.wait("lines", |t| {
        t.lines.iter().filter(|l| l.settled).count() >= 3
    });
    let seconds = room.bench.fakes.largest_input.load(Ordering::SeqCst) / 16_000;
    assert!(seconds <= 28, "a model was given {seconds} s at once");
}

#[test]
fn a_model_that_fails_ends_the_preview_with_a_reason() {
    let mut room = Room::open();
    *room.bench.fakes.crash_after.lock().unwrap() = Some(0);
    room.hear(3000, 20_000);
    let text = room.wait("reason", |t| t.state == LiveState::Off);
    assert!(text.message.is_some());
    // The recording side is unaffected.
    room.hear(1000, 20_000);
}

#[test]
fn stopping_returns_the_draft_and_unloads_the_model() {
    let mut room = Room::open();
    room.hear(3000, 20_000);
    room.wait("line", |t| !t.lines.is_empty());
    let fakes = room.bench.fakes.clone();
    let draft = room.live.stop();
    assert!(draft.lines[0].settled);
    assert!(!fakes.speech_is_loaded());
}

#[test]
fn live_words_carry_on_after_the_mac_slept() {
    let mut room = Room::open();
    room.hear(3000, 20_000);
    room.wait("first line", |t| !t.lines.is_empty());
    room.at_ms += 8 * 3_600_000;
    room.hear(2000, 5_000);
    room.hear(1000, 0);
    let text = room.wait("line after the gap", |t| {
        t.lines.len() == 2 && t.lines[1].settled
    });
    assert_eq!(text.state, LiveState::On);
    assert_eq!(text.lines[1].start_ms, 8 * 3_600_000 + 3000);
}

#[test]
fn an_unclear_line_keeps_the_language_heard_before() {
    let mut room = Room::open();
    room.bench.fakes.bilingual.store(true, Ordering::SeqCst);
    room.hear(3000, 20_000);
    room.hear(1000, 0);
    room.wait("English line", |t| t.lines.iter().any(|l| l.settled));
    room.hear(3000, MIXED_SPEECH as i16);
    room.hear(1000, 0);
    room.wait("unclear line", |t| {
        t.lines.len() == 2 && t.lines.iter().all(|l| l.settled)
    });
    let asked = room.bench.fakes.asked_language.lock().unwrap();
    assert!(
        asked.iter().all(|l| l.as_deref() == Some("en")),
        "{asked:?}"
    );
}

#[test]
fn a_new_language_applies_to_what_is_said_next() {
    let mut room = Room::open();
    room.hear(3000, 20_000);
    room.hear(1000, 0);
    room.wait("first line", |t| t.lines.iter().any(|l| l.settled));
    room.live.set_language(Some("ta".into()));
    room.wait("ready again", |t| t.state == LiveState::On);
    std::thread::sleep(Duration::from_millis(500));
    room.hear(3000, 5_000);
    room.hear(1000, 0);
    room.wait("second line", |t| {
        t.lines.len() == 2 && t.lines.iter().all(|l| l.settled)
    });
    let asked = room.bench.fakes.asked_language.lock().unwrap();
    assert_eq!(asked.last().unwrap().as_deref(), Some("ta"));
}

#[test]
fn a_language_the_model_does_not_know_can_be_changed_back() {
    let mut room = Room::open();
    *room.bench.fakes.languages.lock().unwrap() = vec!["en".into()];
    room.wait("ready", |t| t.state == LiveState::On);
    room.live.set_language(Some("ta".into()));
    std::thread::sleep(Duration::from_millis(500));
    room.live.set_language(Some("en".into()));
    room.wait("ready again", |t| t.state == LiveState::On);
    room.hear(3000, 20_000);
    room.hear(1000, 0);
    room.wait("line", |t| t.lines.iter().any(|l| l.settled));
}

#[test]
fn other_microphones_can_take_over() {
    let mut room = Room::open();
    room.hear(3000, 20_000);
    room.hear(1000, 0);
    room.wait("first line", |t| t.lines.iter().any(|l| l.settled));
    let mut new = room
        .live
        .replace_tracks(vec![Box::new(Discard), Box::new(Discard)]);
    for i in 0..40 {
        let level = if i < 30 { 5_000 } else { 0 };
        for writer in &mut new {
            writer.preview((10_000 + i * 100) * 1000, &[level / 2; 1600]);
        }
    }
    // The one switched away from is no longer listened to.
    room.hear(2000, 20_000);
    let text = room.wait("line from the new ones", |t| {
        t.lines.iter().filter(|l| l.settled).count() == 2
    });
    assert_eq!(text.lines[1].text, "voice1 speaks.");
    assert_eq!(text.lines[1].start_ms, 10_000);
}

#[test]
fn a_model_that_follows_speech_gets_every_sound_once() {
    let mut room = Room::open();
    room.bench.fakes.follows.store(true, Ordering::SeqCst);
    room.wait("ready", |t| t.state == LiveState::On);
    room.hear(1000, 0);
    // In pieces, as from a microphone.
    for _ in 0..15 {
        room.hear(200, 20_000);
        std::thread::sleep(Duration::from_millis(30));
    }
    room.wait("everything followed", |t| {
        t.lines.first().is_some_and(|l| l.text == "heard 3000")
    });
    room.hear(1000, 0);
    let text = room.wait("settled", |t| t.lines.iter().any(|l| l.settled));
    assert_eq!(text.lines[0].text, "voice0 speaks.", "read once more");

    room.hear(2000, 5_000);
    room.wait("a line of its own", |t| {
        t.lines.len() == 2 && t.lines[1].text == "heard 2000"
    });
}
