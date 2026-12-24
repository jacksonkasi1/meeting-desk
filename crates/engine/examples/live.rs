//! Plays a recording into the live preview at real speed and reports how long
//! after each sentence its words appeared, and who was shown as its speaker.
//!
//! live <models-dir> <worker-exe> <speech-model-id> <language|auto> <wav> [plain]
//!
//! With NAME.computer.wav beside NAME.wav it is a call: NAME.wav is the
//! microphone, the other what the Mac played. With NAME.ref (start, end,
//! person) the speakers and delays are measured; the person at the Mac is
//! "me". `plain` leaves the speakers out, to compare delays.

use md_engine::live::{Live, Track};
use md_engine::speakers::Side;
use md_engine::Event;
use md_types::*;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Discard;
impl BlockWriter for Discard {
    fn write(&mut self, _: PcmBlock) -> Result<()> {
        Ok(())
    }
}

/// When each line first showed words, in ms since the start.
type Shown = Arc<Mutex<HashMap<u32, (i64, i64)>>>;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [models, worker, model, language, audio, rest @ ..] = &args[..] else {
        eprintln!("see the usage at the top of live.rs");
        std::process::exit(2);
    };
    let plain = rest.first().is_some_and(|r| r == "plain");
    let audio = Path::new(audio);
    let providers = md_inference::ModelManager::new(models.into(), worker.into()).expect("models");
    let mut sound = vec![(Side::Room, samples(audio))];
    let computer = audio.with_extension("computer.wav");
    if computer.exists() {
        let side = if plain { Side::Room } else { Side::Call };
        sound.push((side, samples(&computer)));
    }
    let mut settings = Settings {
        speech_model: model.clone(),
        ..Default::default()
    };
    if plain {
        settings.speaker_model = "none".into();
    }
    let began = Instant::now();
    let shown = Shown::default();
    let events = {
        let shown = shown.clone();
        Arc::new(move |e| {
            let Event::Live(t) = e else { return };
            let now = began.elapsed();
            if t.lines.is_empty() {
                let message = t.message.unwrap_or_default();
                println!("{:6.1} s  {:?} {message}", now.as_secs_f32(), t.state);
            }
            for l in t.lines {
                println!(
                    "{:6.1} s  {} [{:5.1}] {:7} {}",
                    now.as_secs_f32(),
                    if l.settled { "done " } else { "draft" },
                    l.start_ms as f32 / 1000.0,
                    name(l.speaker),
                    l.text
                );
                // A line that was divided afterwards had its words before.
                let mut shown = shown.lock().unwrap();
                let known = shown.values().any(|s| s.0 > l.start_ms);
                if !known {
                    let first = (l.start_ms, now.as_millis() as i64);
                    shown.entry(l.id).or_insert(first);
                }
            }
        })
    };
    let tracks: Vec<Track> = sound
        .iter()
        .map(|(side, _)| (*side, Box::new(Discard) as Box<dyn BlockWriter>))
        .collect();
    let (live, mut writers) = Live::start(
        "live",
        Some(language.clone()).filter(|l| l != "auto"),
        tracks,
        Arc::new(providers),
        settings,
        events,
        |_| (),
    );
    // So that loading does not count as a delay.
    while live.text().state == LiveState::Starting {
        std::thread::sleep(Duration::from_millis(20));
    }
    let lead = began.elapsed();
    let length = sound[0].1.len().div_ceil(1600);
    for i in 0..length + 40 {
        let due = lead + Duration::from_millis(i as u64 * 100 + 100);
        std::thread::sleep(due.saturating_sub(began.elapsed()));
        for ((_, pcm), writer) in sound.iter().zip(&mut writers) {
            let mut chunk = [0; 1600];
            let from = (i * 1600).min(pcm.len());
            let heard = &pcm[from..(from + 1600).min(pcm.len())];
            chunk[..heard.len()].copy_from_slice(heard);
            writer.preview(i as i64 * 100_000, &chunk);
        }
    }
    let lines = live.stop().lines;
    println!("{} lines", lines.len());
    if let Ok(reference) = std::fs::read_to_string(audio.with_extension("ref")) {
        let lead = lead.as_millis() as i64;
        report(&lines, &shown.lock().unwrap(), &said(&reference), lead);
    }
}

fn samples(file: &Path) -> Vec<i16> {
    let wav = std::fs::read(file).expect("audio");
    let data = wav.windows(4).position(|w| w == b"data");
    wav[data.expect("a WAV file") + 8..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| i16::from_le_bytes(*b))
        .collect()
}

fn name(speaker: Option<LiveSpeaker>) -> String {
    match speaker {
        None => "-".into(),
        Some(LiveSpeaker::You) => "You".into(),
        Some(LiveSpeaker::Others) => "Others".into(),
        Some(LiveSpeaker::Voice { number }) => format!("Voice {number}"),
    }
}

/// Start, end and person of each sentence.
fn said(reference: &str) -> Vec<(i64, i64, String)> {
    let ms = |s: &str| (s.parse::<f64>().unwrap_or(0.0) * 1000.0) as i64;
    reference
        .lines()
        .map(|l| l.split('\t').collect::<Vec<_>>())
        .filter(|p| p.len() > 2)
        .map(|p| (ms(p[0]), ms(p[1]), p[2].to_owned()))
        .collect()
}

fn report(
    lines: &[LiveLine],
    shown: &HashMap<u32, (i64, i64)>,
    said: &[(i64, i64, String)],
    lead: i64,
) {
    let mut lines = lines.to_vec();
    lines.sort_by_key(|l| l.start_ms);
    // A line lasts until the next one, at most.
    let mut each: Vec<(String, String)> = vec![];
    let mut shared = 0;
    for (i, l) in lines.iter().enumerate() {
        let end = lines.get(i + 1).map_or(i64::MAX, |n| n.start_ms);
        let mut people: HashMap<&str, i64> = HashMap::new();
        for (a, b, who) in said {
            let both = end.min(*b) - l.start_ms.max(*a);
            if both > 0 {
                *people.entry(who).or_default() += both;
            }
        }
        let Some((who, _)) = people.iter().max_by_key(|p| p.1) else {
            println!("nobody spoke at {} ms", l.start_ms);
            continue;
        };
        shared += usize::from(people.values().filter(|ms| **ms >= 500).count() > 1);
        each.push(((*who).to_owned(), name(l.speaker)));
    }
    let mut count: HashMap<&(String, String), usize> = HashMap::new();
    each.iter().for_each(|e| *count.entry(e).or_default() += 1);
    let mut count: Vec<_> = count.into_iter().collect();
    count.sort();
    for ((who, label), n) in count {
        println!("{who:8} shown as {label:8} {n} lines");
    }
    println!("{shared} of {} lines hold more than one person", each.len());
    let mut delays: Vec<i64> = shown.values().map(|(at, now)| now - lead - at).collect();
    delays.sort_unstable();
    if let Some(most) = delays.last() {
        println!(
            "first words of {} lines after {} ms (median), {most} ms at most",
            delays.len(),
            delays[delays.len() / 2]
        );
    }
}
