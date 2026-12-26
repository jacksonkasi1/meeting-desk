//! The live preview with fake models: "speech" is a tone, as in `support`.

#[allow(dead_code)]
mod support;

use md_engine::live::{Live, Track};
use md_engine::speakers::Side;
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

fn track(side: Side) -> Track {
    (side, Box::new(Discard))
}

impl Room {
    fn open() -> Self {
        Self::with(Bench::new())
    }

    fn with(bench: Bench) -> Self {
        Self::set(bench, Settings::default())
    }

    fn set(bench: Bench, settings: Settings) -> Self {
        let events: Arc<Mutex<Vec<LiveTranscript>>> = Arc::default();
        let seen = events.clone();
        let (live, mut writers) = Live::start(
            "m1",
            None,
            vec![track(Side::Room)],
            Arc::new(FakeProviders(bench.fakes.clone())),
            settings,
            Arc::new(move |e| {
                if let Event::Live(t) = e {
                    seen.lock().unwrap().push(t);
                }
            }),
            (),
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
        // Reached only when something is wrong, however busy the machine is.
        let end = Instant::now() + Duration::from_secs(60);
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
        .replace_tracks(vec![track(Side::Room), track(Side::Room)]);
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

fn voice(number: u32) -> Option<LiveSpeaker> {
    Some(LiveSpeaker::Voice { number })
}

#[test]
fn voices_in_a_room_are_numbered_after_their_words() {
    let mut room = Room::open();
    // One after another: nobody asks who spoke while much is waiting.
    for (i, level) in [20_000, 5_000, 20_000].into_iter().enumerate() {
        room.hear(3000, level);
        room.hear(1000, 0);
        // By time, not by count: a machine that stands still for a second
        // makes a pause, which ends a line.
        let from = i as i64 * 4000;
        room.wait("a voice", |t| {
            t.lines
                .iter()
                .any(|l| l.start_ms >= from && l.speaker.is_some())
        });
    }
    for line in room.live.text().lines {
        let number = if line.text.starts_with("voice0") {
            1
        } else {
            2
        };
        assert!(
            line.speaker.is_none() || line.speaker == voice(number),
            "{line:?}"
        );
    }
    let events = room.events.lock().unwrap();
    let mut lines = events.iter().flat_map(|e| &e.lines);
    let first = lines.find(|l| l.settled).unwrap();
    assert_eq!(first.speaker, None, "the words do not wait for the voice");
}

#[test]
fn a_quick_answer_in_a_room_gets_a_line_of_its_own_afterwards() {
    let mut room = Room::open();
    room.hear(3000, 20_000);
    room.hear(200, 0);
    room.hear(3000, 5_000);
    room.hear(1000, 0);
    room.wait("two lines", |t| {
        t.lines.len() == 2 && t.lines.iter().all(|l| l.speaker.is_some())
    });
    room.hear(3000, 20_000);
    room.hear(1000, 0);
    let text = room.wait("the next line", |t| {
        t.lines.len() == 3 && t.lines.iter().all(|l| l.speaker.is_some())
    });
    let lines: Vec<_> = text
        .lines
        .iter()
        .map(|l| (l.start_ms, l.text.as_str(), l.speaker))
        .collect();
    let expected = [
        (0, "voice0 speaks.", voice(1)),
        (3200, "voice1 speaks.", voice(2)),
        (7200, "voice0 speaks.", voice(1)),
    ];
    assert_eq!(lines, expected);
    assert!(text.lines.is_sorted_by_key(|l| l.id), "{text:?}");
}

#[test]
fn without_the_speaker_model_words_still_appear() {
    let bench = Bench::new();
    bench.fakes.no_speaker_model.store(true, Ordering::SeqCst);
    let mut room = Room::with(bench);
    for level in [20_000, 5_000] {
        room.hear(3000, level);
        room.hear(1000, 0);
    }
    let text = room.wait("lines", |t| {
        t.lines.len() == 2 && t.lines.iter().all(|l| l.settled)
    });
    assert!(text.lines.iter().all(|l| l.speaker.is_none()));
    assert_eq!(text.state, LiveState::On);
}

#[test]
fn each_side_of_a_call_has_lines_of_its_own() {
    let room = Room::open();
    let mut call = room
        .live
        .replace_tracks(vec![track(Side::Room), track(Side::Call)]);
    let mut at = 0;
    // Quick answers, without a pause that would end a line by itself.
    let mut hear = |ms: i64, me: i16, others: i16| {
        for _ in 0..ms / 100 {
            // Every other sample, so that there is sound in every band.
            let sound = |level: i16| -> Vec<i16> {
                (0..1600)
                    .map(|i| if i % 7 < 3 { level } else { -level })
                    .collect()
            };
            call[0].preview(at * 1000, &sound(me));
            call[1].preview(at * 1000, &sound(others));
            at += 100;
        }
    };
    hear(3000, 20_000, 0);
    hear(200, 0, 0);
    hear(3000, 0, 5_000);
    hear(200, 0, 0);
    hear(3000, 20_000, 0);
    hear(1500, 0, 0);
    let text = room.wait("three lines", |t| {
        t.lines.len() == 3
            && t.lines.iter().all(|l| l.settled)
            && matches!(t.lines[1].speaker, Some(LiveSpeaker::Voice { .. }))
    });
    let speakers: Vec<_> = text.lines.iter().map(|l| l.speaker).collect();
    let you = Some(LiveSpeaker::You);
    assert_eq!(speakers, [you, voice(1), you], "{text:?}");
    let words: Vec<_> = text.lines.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(
        words,
        ["voice0 speaks.", "voice1 speaks.", "voice0 speaks."]
    );
}

#[test]
fn a_computer_that_plays_nothing_does_not_make_it_a_call() {
    let room = Room::open();
    let mut tracks = room
        .live
        .replace_tracks(vec![track(Side::Room), track(Side::Call)]);
    let mut hear = |from: i64, to: i64, me: i16, others: i16| {
        for at in from / 100..to / 100 {
            for (writer, level) in tracks.iter_mut().zip([me, others]) {
                let sound: Vec<i16> = (0..1600)
                    .map(|i| if i % 7 < 3 { level } else { -level })
                    .collect();
                writer.preview(at * 100_000, &sound);
            }
        }
    };
    hear(0, 3000, 20_000, 0);
    hear(3000, 4000, 0, 0);
    room.wait("a voice in the room", |t| {
        t.lines.len() == 1 && t.lines[0].speaker == voice(1)
    });
    // Then somebody on the other side speaks.
    hear(4000, 7000, 0, 5_000);
    hear(7000, 8000, 0, 0);
    let text = room.wait("both sides", |t| {
        t.lines.len() == 2 && t.lines[1].speaker == voice(1)
    });
    assert_eq!(text.lines[0].speaker, Some(LiveSpeaker::You), "{text:?}");
}

#[test]
fn this_mac_goes_on_when_the_voice_service_is_switched_off() {
    let bench = Bench::new();
    bench.fakes.sign_text.store(true, Ordering::SeqCst);
    let mut settings = Settings::default();
    settings.online.voice = Some(VoiceService::Deepgram);
    let own = settings.speech_model.clone();
    let mut room = Room::set(bench, settings);
    room.hear(2000, 20_000);
    room.hear(1000, 0);
    let text = room.wait("first line", |t| t.lines.iter().any(|l| l.settled));
    assert_eq!(text.lines[0].text, "voice0 online:deepgram.");

    // As the real one does, the service then refuses any more sound.
    room.bench
        .fakes
        .service_is_off
        .store(true, Ordering::SeqCst);
    room.hear(2000, 20_000);
    room.hear(1000, 0);
    let text = room.wait("second line", |t| {
        t.lines.iter().filter(|l| l.settled).count() == 2
    });
    assert_eq!(text.lines[1].text, format!("voice0 {own}."));
    assert_ne!(text.state, LiveState::Off);
}

#[test]
fn the_last_words_still_arrive_after_a_recording_ends() {
    let bench = Bench::new();
    bench.fakes.sign_text.store(true, Ordering::SeqCst);
    let mut room = Room::set(bench, with_codex());
    assert!(room.live.keeps_words());
    room.hear(500, 0);
    room.hear(2000, 20_000);
    room.hear(1000, 0);
    // Stopped in the middle of a word, before anything was written.
    room.hear(1300, 5_000);
    let shown = room.live.shown();
    let lines = room.live.finish();
    let said: Vec<_> = lines.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(said, ["voice0 online:codex.", "voice1 online:codex."]);
    assert!((lines[1].start_ms - 3500).abs() <= 100, "{lines:?}");
    assert!((lines[1].end_ms - 4800).abs() <= 300, "{lines:?}");
    assert!(shown.lock().unwrap().lines.iter().all(|l| l.settled));
}

fn with_codex() -> Settings {
    let mut settings = Settings::default();
    settings.online.connected = vec![OnlineApp::Codex];
    settings.online.voice = Some(VoiceService::Codex);
    settings
}

#[test]
fn a_service_never_gets_the_same_sound_twice() {
    let bench = Bench::new();
    bench.fakes.follows.store(true, Ordering::SeqCst);
    let fakes = bench.fakes.clone();
    let mut room = Room::set(bench, with_codex());
    // Too long for one line, which then ends at the short breath.
    room.hear(13_000, 20_000);
    room.hear(200, 0);
    for _ in 0..12 {
        room.hear(400, 20_000);
        std::thread::sleep(Duration::from_millis(60));
    }
    room.hear(1000, 0);
    room.wait("both lines", |t| {
        t.lines.len() >= 2 && t.lines.iter().all(|l| l.settled)
    });
    room.live.finish();
    let given = fakes.followed_ms.load(Ordering::SeqCst);
    assert!(given <= 17_800, "{given}");
}

#[test]
fn the_rest_of_a_word_goes_to_the_line_that_ended() {
    let bench = Bench::new();
    let fakes = bench.fakes.clone();
    let mut room = Room::set(bench, with_codex());
    room.hear(2000, 20_000);
    room.hear(1000, 0);
    room.wait("settled line", |t| t.lines.iter().any(|l| l.settled));
    *fakes.rest_of_line.lock().unwrap() = Some("து".into());
    room.hear(1000, 0);
    let text = room.wait("whole word", |t| t.lines[0].text.ends_with("து"));
    assert_eq!(text.lines.len(), 1);
    let kept = room.live.finish();
    assert_eq!(kept[0].text, text.lines[0].text);
}

#[test]
fn nothing_is_kept_once_the_service_is_switched_off() {
    let bench = Bench::new();
    let fakes = bench.fakes.clone();
    let mut room = Room::set(bench, with_codex());
    room.hear(2000, 20_000);
    room.hear(1000, 0);
    room.wait("settled line", |t| t.lines.iter().any(|l| l.settled));
    fakes.service_is_off.store(true, Ordering::SeqCst);
    room.hear(2000, 5_000);
    room.hear(1000, 0);
    room.wait("words of this Mac", |t| t.lines.len() == 2);
    room.hear(2000, 5_000);
    assert!(room.live.finish().is_empty());
}

#[test]
fn words_of_this_macs_own_model_are_not_kept() {
    assert!(!Room::open().live.keeps_words());
    let mut settings = Settings::default();
    // This one hears the finished recording again, with more context.
    settings.online.voice = Some(VoiceService::Deepgram);
    assert!(!Room::set(Bench::new(), settings).live.keeps_words());
}

/// A recording of a microphone and of the sound of the Mac. Each is a tone
/// whose loudness tells the stand-ins who it is: they answer with the voice
/// of the sound they were given, and the louder one covers the other.
struct Call {
    room: Room,
    tracks: Vec<Box<dyn BlockWriter>>,
    at_ms: i64,
}

/// The person at the Mac, far quieter than what the Mac plays.
const ME: i16 = 8_000;
const VIDEO: i16 = 20_000;

impl Call {
    fn open(room: Room) -> Self {
        room.wait("ready", |t| t.state == LiveState::On);
        let tracks = room
            .live
            .replace_tracks(vec![track(Side::Room), track(Side::Call)]);
        Self {
            room,
            tracks,
            at_ms: 0,
        }
    }

    /// In pieces, as from a microphone.
    fn hear(&mut self, ms: i64, me: i16, computer: i16) {
        for i in 0..ms / 100 {
            for (writer, level) in self.tracks.iter_mut().zip([me, computer]) {
                // Every other sample, so that there is sound in every band.
                let sound: Vec<i16> = (0..1600)
                    .map(|i| if i % 7 < 3 { level } else { -level })
                    .collect();
                writer.preview(self.at_ms * 1000, &sound);
            }
            self.at_ms += 100;
            if i % 2 == 1 {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }

    /// The lines that began while the person spoke, from `from` to `to` ms.
    fn began(text: &LiveTranscript, from: i64, to: i64) -> Vec<&LiveLine> {
        let during = |l: &&LiveLine| l.start_ms >= from - 400 && l.start_ms < to - 400;
        text.lines.iter().filter(during).collect()
    }
}

#[test]
fn the_person_is_written_from_the_microphone_while_the_computer_plays() {
    let mut call = Call::open(Room::open());
    call.hear(4000, 0, VIDEO);
    call.hear(3000, ME, VIDEO);
    call.hear(3500, 0, VIDEO);
    call.hear(1500, 0, 0);
    let text = call.room.wait("everything settled", |t| {
        t.lines.iter().any(|l| l.start_ms >= 6500) && t.lines.iter().all(|l| l.settled)
    });
    let mine: Vec<_> = text
        .lines
        .iter()
        .filter(|l| l.text.contains("voice1"))
        .collect();
    assert_eq!(
        mine.len(),
        1,
        "what the person said is written once: {text:?}"
    );
    assert_eq!(mine[0].speaker, Some(LiveSpeaker::You), "{text:?}");
    assert!((mine[0].start_ms - 4000).abs() <= 400, "{text:?}");
    for line in text.lines.iter().filter(|l| l.text.contains("voice0")) {
        assert_ne!(line.speaker, Some(LiveSpeaker::You), "{text:?}");
    }
    // A model of this Mac also reads what the computer played meanwhile.
    let during = Call::began(&text, 4000, 7000);
    assert!(
        during.iter().any(|l| l.text.contains("voice0")),
        "the video under the person is written too: {text:?}"
    );
    assert!(
        text.lines
            .iter()
            .all(|l| l.text.matches("voice").count() == 1),
        "no line joins two voices: {text:?}"
    );
}

#[test]
fn a_service_hears_one_side_at_a_time_and_the_person_first() {
    let bench = Bench::new();
    bench.fakes.follows.store(true, Ordering::SeqCst);
    bench.fakes.sign_text.store(true, Ordering::SeqCst);
    let fakes = bench.fakes.clone();
    let mut call = Call::open(Room::set(bench, with_codex()));
    call.hear(4000, 0, VIDEO);
    call.hear(3000, ME, VIDEO);
    call.hear(3500, 0, VIDEO);
    call.hear(1500, 0, 0);
    let shown = call.room.live.shown();
    let kept = call.room.live.finish();
    let said: Vec<_> = kept.iter().map(|l| (l.text.as_str(), l.computer)).collect();
    let expected = [
        ("voice0 online:codex.", true),
        ("voice1 online:codex.", false),
        ("voice0 online:codex.", true),
    ];
    assert_eq!(said, expected, "{kept:?}");
    assert!((kept[1].start_ms - 4000).abs() <= 400, "{kept:?}");
    assert!((kept[1].end_ms - 7000).abs() <= 400, "{kept:?}");
    let text = shown.lock().unwrap().clone();
    let you: Vec<_> = text
        .lines
        .iter()
        .filter(|l| l.speaker == Some(LiveSpeaker::You))
        .collect();
    assert_eq!(you.len(), 1, "{text:?}");
    assert_eq!(you[0].text, "voice1 online:codex.");
    // One call: it never got more sound than there was time.
    let given = fakes.followed_ms.load(Ordering::SeqCst);
    assert!(given <= 12_000, "{given}");
}

#[test]
fn music_opens_no_line_and_takes_nothing_of_the_call() {
    let bench = Bench::new();
    bench.fakes.follows.store(true, Ordering::SeqCst);
    bench.fakes.sign_text.store(true, Ordering::SeqCst);
    let fakes = bench.fakes.clone();
    let mut call = Call::open(Room::set(bench, with_codex()));
    let music = MUSIC as i16 + 1_000;
    call.hear(4000, 0, music);
    call.hear(3000, ME, music);
    call.hear(2500, 0, music);
    call.hear(1500, 0, 0);
    let shown = call.room.live.shown();
    let kept = call.room.live.finish();
    let said: Vec<_> = kept.iter().map(|l| (l.text.as_str(), l.computer)).collect();
    assert_eq!(said, [("voice1 online:codex.", false)], "{kept:?}");
    assert!((kept[0].start_ms - 4000).abs() <= 400, "{kept:?}");
    let text = shown.lock().unwrap().clone();
    assert_eq!(text.lines.len(), 1, "{text:?}");
    assert_ne!(text.lines[0].speaker, Some(LiveSpeaker::Others));
    // Only the person's three seconds went to the service.
    let given = fakes.followed_ms.load(Ordering::SeqCst);
    assert!(given <= 3_400, "{given}");
}

/// A preview of a meeting that the store has, with its lines kept there.
fn kept_room() -> (Room, md_store::Store, String) {
    let bench = Bench::new();
    let store = bench.store();
    let new = md_store::NewMeeting {
        title: "Call".into(),
        origin: MeetingOrigin::Recorded,
        source_name: None,
        language: None,
        expected_speakers: None,
    };
    let (meeting, _) = store
        .create_meeting(new, RecoveryPolicy::Recoverable, &[])
        .unwrap();
    let (live, mut writers) = Live::start(
        &meeting.id,
        None,
        vec![track(Side::Room)],
        Arc::new(FakeProviders(bench.fakes.clone())),
        Settings::default(),
        Arc::new(|_| {}),
        (),
    );
    live.keep_in(store.clone());
    let room = Room {
        bench,
        live,
        writer: writers.remove(0),
        events: Arc::default(),
        at_ms: 0,
    };
    (room, store, meeting.id)
}

#[test]
fn what_was_heard_is_in_the_database_when_listening_stops() {
    let (mut room, store, id) = kept_room();
    room.hear(3000, 20_000);
    room.hear(1000, 0);
    room.wait("settled line", |t| t.lines.iter().any(|l| l.settled));
    // Still being said when the recording stops.
    room.hear(2000, 5_000);
    room.wait("second line", |t| t.lines.len() == 2);
    let draft = room.live.stop();
    let saved = store.live_words(&id).unwrap();
    assert_eq!(saved, draft.lines, "every line, the unfinished one too");
    assert_eq!(saved[0].text, "voice0 speaks.");
}

#[test]
fn lines_are_saved_while_the_recording_goes_on() {
    let (mut room, store, id) = kept_room();
    room.hear(3000, 20_000);
    room.hear(1000, 0);
    room.wait("settled line", |t| t.lines.iter().any(|l| l.settled));
    // The app could end here without warning. Sound keeps coming meanwhile.
    let end = Instant::now() + Duration::from_secs(30);
    while store.live_words(&id).unwrap().is_empty() {
        assert!(Instant::now() < end, "nothing was saved by itself");
        room.hear(100, 0);
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(store.live_words(&id).unwrap()[0].text, "voice0 speaks.");
}

#[test]
fn a_preview_whose_lines_cannot_be_saved_goes_on() {
    let mut room = Room::open();
    // No meeting is called "m1" here, so every attempt to save fails.
    room.live.keep_in(room.bench.store());
    room.hear(3000, 20_000);
    room.hear(1000, 0);
    room.wait("settled line", |t| t.lines.iter().any(|l| l.settled));
    assert!(!room.live.stop().lines.is_empty());
}
