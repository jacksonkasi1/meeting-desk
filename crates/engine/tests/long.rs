//! Meetings of 1 to 8 hours, processed end to end with the real store, queue
//! and pipeline. These are accelerated fixture tests: hours of generated tones
//! are written and processed as fast as the machine allows, with fake models.
//! They show that nothing is lost and that memory stays bounded. They say
//! nothing about real-time recording, model speed or accuracy.
//!
//! One hour runs by default. The others, each in its own process so that its
//! memory figure is its own:
//!
//! ```sh
//! for h in two four eight; do
//!   cargo test -p md-engine --test long -- --ignored --nocapture ${h}_hours
//! done
//! ```

#[allow(dead_code)]
mod support;

use md_engine::Providers;
use md_store::{NewMeeting, NewTrack, Store};
use md_types::*;
use std::f64::consts::TAU;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};
use support::*;

const RATE: usize = SAMPLE_RATE as usize;
const BLOCK: usize = 10 * RATE;
/// A device clock this much slow moves an 8-hour meeting by almost 2 s.
const DRIFT: f64 = 60e-6;
const MISSING_US: i64 = 7_000_000;
const MEMORY_LIMIT_MB: usize = 120;

/// Every word is a tone whose pitch is its number, so a lost, repeated or cut
/// word is visible in the transcript.
const NUMBERS: usize = 97;
const LOWEST_HZ: f64 = 300.0;
const STEP_HZ: f64 = 20.0;
const ANN: f64 = 20_000.0;
const BOB: f64 = 5_000.0;

#[derive(Clone, Copy)]
struct Said {
    number: usize,
    ann: bool,
    start_ms: i64,
    end_ms: i64,
}

/// Writes audio block by block, as a recording does.
struct Tape {
    writer: Box<dyn BlockWriter>,
    pending: Vec<i16>,
    written: usize,
    lost_us: i64,
    gap: bool,
}

impl Tape {
    fn sample(&self) -> usize {
        self.written + self.pending.len()
    }

    fn time_us(&self, sample: usize) -> i64 {
        self.lost_us + (sample as f64 * 1e6 / RATE as f64 * (1.0 + DRIFT)) as i64
    }

    fn now_ms(&self) -> i64 {
        self.time_us(self.sample()) / 1000
    }

    fn tone(&mut self, ms: usize, hz: f64, level: f64) {
        for i in 0..ms * RATE / 1000 {
            let s = (i as f64 * hz * TAU / RATE as f64).sin() * level;
            self.pending.push(s as i16);
            if self.pending.len() == BLOCK {
                self.flush();
            }
        }
    }

    fn silence(&mut self, ms: usize) {
        self.tone(ms, 0.0, 0.0);
    }

    /// The device stops for a while, as when a microphone is unplugged.
    fn lose_audio(&mut self) {
        self.flush();
        self.lost_us += MISSING_US;
        self.gap = true;
    }

    fn flush(&mut self) {
        if self.pending.is_empty() {
            return;
        }
        let samples = std::mem::replace(&mut self.pending, Vec::with_capacity(BLOCK));
        let end = self.written + samples.len();
        self.writer
            .write(PcmBlock {
                start_us: self.time_us(self.written),
                end_us: self.time_us(end),
                gap_before: std::mem::take(&mut self.gap),
                samples: samples.into(),
            })
            .unwrap();
        self.written = end;
    }
}

/// Repeatable variety without a dependency.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, from: usize, to: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1);
        from + (self.0 >> 33) as usize % (to - from)
    }
}

/// Ann and Bob take turns. Ann opens and closes the meeting, and once holds a
/// 12-minute monologue without a pause to cut at. Audio is lost halfway.
fn converse(tape: &mut Tape, hours: usize) -> Vec<Said> {
    let total = hours * 3600 * RATE;
    let mut dice = Dice(hours as u64);
    let mut said = Vec::new();
    let mut ann = true;
    let mut monologue = false;
    let mut lost = false;
    tape.silence(700);
    loop {
        let closing = tape.sample() >= total && ann;
        let long = ann && !monologue && tape.sample() > total / 5;
        monologue |= long;
        let words = if long { 12 * 80 } else { dice.roll(3, 16) };
        for _ in 0..words {
            let number = said.len() % NUMBERS;
            let start_ms = tape.now_ms();
            let hz = LOWEST_HZ + STEP_HZ * number as f64;
            tape.tone(dice.roll(400, 900), hz, if ann { ANN } else { BOB });
            said.push(Said {
                number,
                ann,
                start_ms,
                end_ms: tape.now_ms(),
            });
            tape.silence(120);
        }
        tape.silence(dice.roll(300, 2_500));
        if closing {
            tape.flush();
            return said;
        }
        if !lost && tape.sample() > total / 2 {
            lost = true;
            tape.lose_audio();
            tape.silence(500);
        }
        ann = !ann;
    }
}

fn record(store: &Store, hours: usize) -> (String, Vec<Said>) {
    let new = NewMeeting {
        title: format!("{hours} h"),
        origin: MeetingOrigin::Recorded,
        source_name: None,
        language: None,
        expected_speakers: None,
    };
    let track = NewTrack {
        label: "Microphone".into(),
        participant: None,
    };
    let (m, tracks) = store
        .create_meeting(new, RecoveryPolicy::Recoverable, &[track])
        .unwrap();
    let mut tape = Tape {
        writer: store.block_writer(&m.id, &tracks[0].id).unwrap(),
        pending: Vec::with_capacity(BLOCK),
        written: 0,
        lost_us: 0,
        gap: false,
    };
    let said = converse(&mut tape, hours);
    store.set_meeting_duration(&m.id, tape.now_ms()).unwrap();
    store.finish_audio(&m.id).unwrap();
    (m.id, said)
}

/// A tone found in audio, with times relative to that audio.
struct Tone {
    number: i64,
    ann: bool,
    start_ms: i64,
    end_ms: i64,
}

fn tones(pcm: &[i16]) -> Vec<Tone> {
    const QUIET: usize = 80;
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(skip) = pcm[at..].iter().position(|s| s.unsigned_abs() > 100) {
        let start = at + skip;
        let (mut end, mut peak, mut rising) = (start, 0, None);
        let (mut first, mut last, mut crossings) = (0, 0, 0);
        for (i, &s) in pcm.iter().enumerate().skip(start) {
            if s.unsigned_abs() > 100 {
                end = i + 1;
                peak = peak.max(s.unsigned_abs());
                if rising.is_some_and(|r| r != (s > 0)) {
                    crossings += 1;
                    last = i;
                    if crossings == 1 {
                        first = i;
                    }
                }
                rising = Some(s > 0);
            } else if i - end > QUIET {
                break;
            }
        }
        let half_cycles = f64::from((crossings - 1).max(0));
        let hz = half_cycles * RATE as f64 / (2 * (last - first).max(1)) as f64;
        out.push(Tone {
            number: ((hz - LOWEST_HZ) / STEP_HZ).round() as i64,
            ann: f64::from(peak) > 2.0 * BOB,
            start_ms: (start * 1000 / RATE) as i64,
            end_ms: (end * 1000 / RATE) as i64,
        });
        at = end;
    }
    out
}

/// Joins tones less than `pause_ms` apart, by one voice if `by_voice`.
fn join(tones: Vec<Tone>, pause_ms: i64, by_voice: bool) -> Vec<Tone> {
    let mut out: Vec<Tone> = Vec::new();
    for t in tones {
        match out.last_mut() {
            Some(last)
                if t.start_ms - last.end_ms < pause_ms && (!by_voice || last.ann == t.ann) =>
            {
                last.end_ms = t.end_ms
            }
            _ => out.push(t),
        }
    }
    out
}

/// The most samples each kind of model was given at once.
#[derive(Default)]
struct Largest {
    speech: AtomicUsize,
    vad: AtomicUsize,
    diarizer: AtomicUsize,
    embedder: AtomicUsize,
}

struct Listener(Arc<Largest>, ModelDescriptor);

impl ModelProvider for Listener {
    fn descriptor(&self) -> &ModelDescriptor {
        &self.1
    }
    fn load(&mut self) -> Result<()> {
        Ok(())
    }
    fn unload(&mut self) {}
    fn health(&self) -> Health {
        Health::Loaded
    }
}

impl SpeechToTextProvider for Listener {
    fn transcribe(
        &mut self,
        pcm: &[i16],
        _: &TranscribeOptions,
        _: &CancelToken,
    ) -> Result<Vec<SpeechSegment>> {
        self.0.speech.fetch_max(pcm.len(), Ordering::SeqCst);
        let words: Vec<Word> = tones(pcm)
            .into_iter()
            .map(|t| Word {
                start_ms: t.start_ms,
                end_ms: t.end_ms,
                text: format!(" {}", t.number),
                probability: 0.9,
            })
            .collect();
        let (Some(first), Some(last)) = (words.first(), words.last()) else {
            return Ok(vec![]);
        };
        Ok(vec![SpeechSegment {
            start_ms: first.start_ms,
            end_ms: last.end_ms,
            text: words.iter().map(|w| w.text.as_str()).collect(),
            language: Some("en".into()),
            words,
            no_speech_probability: 0.0,
            confidence: 0.9,
        }])
    }
}

impl VoiceActivityProvider for Listener {
    fn detect(&mut self, pcm: &[i16], _: &CancelToken) -> Result<Vec<Span>> {
        self.0.vad.fetch_max(pcm.len(), Ordering::SeqCst);
        Ok(join(tones(pcm), 200, false)
            .into_iter()
            .map(|t| Span {
                start_ms: t.start_ms,
                end_ms: t.end_ms,
            })
            .collect())
    }
}

impl SpeakerDiarizationProvider for Listener {
    fn diarize(
        &mut self,
        pcm: &[i16],
        _: Option<u32>,
        _: &CancelToken,
    ) -> Result<Vec<SpeakerTurn>> {
        self.0.diarizer.fetch_max(pcm.len(), Ordering::SeqCst);
        let turns = join(tones(pcm), 300, true);
        // Numbered by appearance in this call, as real diarizers do.
        let first = turns.first().is_some_and(|t| t.ann);
        Ok(turns
            .into_iter()
            .map(|t| SpeakerTurn {
                start_ms: t.start_ms,
                end_ms: t.end_ms,
                speaker: u32::from(t.ann != first),
            })
            .collect())
    }
}

impl SpeakerEmbeddingProvider for Listener {
    fn embed(&mut self, pcm: &[i16], _: &CancelToken) -> Result<Option<Vec<f32>>> {
        self.0.embedder.fetch_max(pcm.len(), Ordering::SeqCst);
        let peak = pcm.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
        let ann = f64::from(peak) > 2.0 * BOB;
        Ok(Some(if ann { vec![1.0, 0.0] } else { vec![0.0, 1.0] }))
    }
}

struct Listeners(Arc<Largest>);

impl Listeners {
    fn make(&self, id: &str, purpose: ModelPurpose) -> Box<Listener> {
        Box::new(Listener(self.0.clone(), descriptor(id, purpose)))
    }
}

impl Providers for Listeners {
    fn speech(&self, id: &str, _: bool) -> Result<Box<dyn SpeechToTextProvider>> {
        Ok(self.make(id, ModelPurpose::SpeechToText))
    }
    fn diarizer(&self, id: &str) -> Result<Box<dyn SpeakerDiarizationProvider>> {
        Ok(self.make(id, ModelPurpose::SpeakerDiarization))
    }
    fn embedder(&self, id: &str) -> Result<Box<dyn SpeakerEmbeddingProvider>> {
        Ok(self.make(id, ModelPurpose::SpeakerDiarization))
    }
    fn vad(&self) -> Result<Box<dyn VoiceActivityProvider>> {
        Ok(self.make("vad", ModelPurpose::VoiceActivity))
    }
}

/// Memory in use now and the most ever used by this process, in bytes.
#[allow(deprecated)] // libc points to the mach2 crate, a new dependency.
fn memory() -> (usize, usize) {
    // SAFETY: `info` is a plain C struct, and `count` is its size in the
    // units the call expects.
    unsafe {
        let mut info: libc::mach_task_basic_info = std::mem::zeroed();
        let words = std::mem::size_of_val(&info) / std::mem::size_of::<libc::natural_t>();
        let mut count = words as libc::mach_msg_type_number_t;
        let status = libc::task_info(
            libc::mach_task_self(),
            libc::MACH_TASK_BASIC_INFO,
            (&raw mut info).cast(),
            &mut count,
        );
        assert_eq!(status, libc::KERN_SUCCESS);
        (info.resident_size as usize, info.resident_size_max as usize)
    }
}

fn meeting_lasting(hours: usize) {
    // The memory figure is for the whole process, so one meeting at a time.
    static ALONE: Mutex<()> = Mutex::new(());
    static BASELINE: OnceLock<usize> = OnceLock::new();
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let baseline = *BASELINE.get_or_init(|| memory().0);

    let b = Bench::new();
    let largest: Arc<Largest> = Arc::default();
    let engine = b.start_with(b.store(), Arc::new(Listeners(largest.clone())), |_| {});
    let started = Instant::now();
    let (id, said) = record(&engine.store, hours);
    let recorded = started.elapsed();
    engine.enqueue(&id).unwrap();
    let limit = Duration::from_secs(1200);
    let m = wait_up_to(limit, &engine, &id, finished);
    let processed = started.elapsed() - recorded;
    let growth = (memory().1 - baseline) >> 20;
    let seconds = |n: &AtomicUsize| n.load(Ordering::SeqCst) as f64 / RATE as f64;
    let inputs = [
        seconds(&largest.speech),
        seconds(&largest.vad),
        seconds(&largest.diarizer),
        seconds(&largest.embedder),
    ];
    eprintln!(
        "{hours} h ({} min, {} words): written in {recorded:.1?}, processed in {processed:.1?}, \
         peak memory growth {growth} MB, largest inputs {inputs:.1?} s",
        m.duration_ms / 60_000,
        said.len(),
    );
    // The lost audio is flagged for review.
    assert_eq!(m.status, MeetingStatus::NeedsReview);

    let t = engine.store.transcript(&id).unwrap();
    assert_eq!(t.speakers.len(), 2);
    let ann = &t.segments[0].speaker_id;
    assert!(ann.is_some());
    assert_eq!(&t.segments.last().unwrap().speaker_id, ann);

    let mut next = 0;
    for s in &t.segments {
        let first = next;
        for word in s.text.split_whitespace() {
            let expected = said.get(next).expect("more words than were said");
            let at = s.start_ms / 1000;
            assert_eq!(word, expected.number.to_string(), "word {next}, {at} s");
            assert!(s.speaker_id.is_some(), "word {next}, {at} s");
            assert_eq!(&s.speaker_id == ann, expected.ann, "word {next}, {at} s");
            next += 1;
        }
        let near = |a: i64, b: i64| (a - b).abs() <= 20;
        assert!(near(s.start_ms, said[first].start_ms), "{s:?}");
        assert!(near(s.end_ms, said[next - 1].end_ms), "{s:?}");
    }
    assert_eq!(next, said.len(), "the end of the meeting is missing");
    let flagged: Vec<_> = t.segments.iter().filter(|s| !s.review.is_empty()).collect();
    assert!(flagged.len() <= 2, "{flagged:?}");
    assert!(flagged.iter().all(|s| s.review == [ReviewReason::AudioGap]));

    for (given, most) in inputs.iter().zip([30.0, 300.0, 660.0, 30.0]) {
        assert!(*given > 0.0 && *given <= most, "{inputs:?}");
    }
    assert!(growth <= MEMORY_LIMIT_MB, "memory grew by {growth} MB");
}

#[test]
fn one_hour_is_complete_in_bounded_memory() {
    meeting_lasting(1);
}

#[test]
#[ignore = "slow; see the top of this file"]
fn two_hours_are_complete_in_bounded_memory() {
    meeting_lasting(2);
}

#[test]
#[ignore = "slow; see the top of this file"]
fn four_hours_are_complete_in_bounded_memory() {
    meeting_lasting(4);
}

#[test]
#[ignore = "slow; see the top of this file"]
fn eight_hours_are_complete_in_bounded_memory() {
    meeting_lasting(8);
}
