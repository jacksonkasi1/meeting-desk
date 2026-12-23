//! Needs the large models and macOS voices, so it runs only on request:
//!
//! cargo test -p md-inference --test real_models -- --ignored --nocapture --test-threads=1

mod support;

use md_types::*;
use serde_json::json;
use std::time::Instant;
use support::{speech as clip_of, *};

const LARGE: &str = "whisper-large-v3";
const TURBO: &str = "whisper-large-v3-turbo";
const SPEAKERS: &str = "pyannote-segmentation-3.0-wespeaker";

fn text(segments: &[SpeechSegment]) -> String {
    segments.iter().map(|s| s.text.as_str()).collect()
}

fn measure(id: &str, label: &str, options: &[(&str, serde_json::Value)]) {
    let manager = real_models(Some(&catalogue_with(id, options)));
    let mut speech = manager.speech_to_text(id, true).unwrap();
    let started = Instant::now();
    speech.load().unwrap();
    let load = started.elapsed();
    let windows = [
        window("en-rishi-a", "en-rishi-b"),
        window("en-samantha-a", "en-samantha-b"),
        window("en-daniel-b", "en-daniel-c"),
        window("en-karen-a", "en-karen-c"),
        window("hi-lekha-a", "hi-lekha-b"),
        window("ta-vani-a", "ta-vani-b"),
    ];
    let options = TranscribeOptions {
        language: None,
        candidate_languages: vec!["en".into(), "hi".into(), "ta".into()],
        ..Default::default()
    };
    speech
        .transcribe(&windows[0].0, &options, &never())
        .unwrap();
    println!("== {id} [{label}] load {:.1} s", load.as_secs_f32());
    let mut heard: std::collections::BTreeMap<String, [Vec<f32>; 4]> = Default::default();
    let (mut audio, mut spent) = (0.0, 0.0);
    for (pcm, said, truth, language) in &windows {
        let started = Instant::now();
        let segments = speech.transcribe(pcm, &options, &never()).unwrap();
        spent += started.elapsed().as_secs_f32();
        audio += pcm.len() as f32 / RATE as f32;
        assert!(
            segments
                .iter()
                .all(|s| s.language.as_ref() == Some(language)),
            "language"
        );
        let words: Vec<Word> = segments.iter().flat_map(|s| s.words.clone()).collect();
        let (wer, cer) = error_rates(said, &text(&segments));
        let row = heard.entry(language.clone()).or_default();
        row[0].push(wer);
        row[1].push(cer);
        for error in start_errors(truth, &words) {
            row[2].push(error as f32);
            row[3].push(error.abs() as f32);
        }
    }
    for (language, [wer, cer, signed, size]) in heard {
        let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
        println!(
            "{language}: WER {:.1}% CER {:.1}% | start error ms: median {:.0}, p90 {:.0}, bias {:.0} (n={})",
            mean(&wer) * 100.0,
            mean(&cer) * 100.0,
            percentile(&size, 0.5),
            percentile(&size, 0.9),
            percentile(&signed, 0.5),
            size.len()
        );
    }
    let peak = manager.workers()[0].peak_memory_bytes as f32 / 1e9;
    println!("speed {:.1}x real time, peak {peak:.2} GB", audio / spent);
}

#[test]
#[ignore = "measurement; needs the large models"]
fn compare_speech_settings() {
    for (id, preset) in [(LARGE, "large-v3"), (TURBO, "large-v3-turbo")] {
        for beam in [1, 2, 5] {
            measure(
                id,
                &format!("beam {beam}, aligned"),
                &[
                    ("beamSize", json!(beam)),
                    ("alignment", json!(preset)),
                    ("flashAttention", json!(false)),
                ],
            );
        }
        for beam in [1, 5] {
            measure(
                id,
                &format!("beam {beam}, timestamp tokens, flash attention"),
                &[
                    ("beamSize", json!(beam)),
                    ("alignment", json!(null)),
                    ("flashAttention", json!(true)),
                ],
            );
        }
    }
}

#[test]
#[ignore = "measurement; needs the speaker model"]
fn compare_clustering_thresholds() {
    let scenes: Vec<(&str, Vec<&str>)> = vec![
        ("2 mixed", vec!["rishi", "samantha"]),
        ("2 women", vec!["karen", "moira"]),
        ("2 men", vec!["rishi", "daniel"]),
        ("3", vec!["rishi", "samantha", "daniel"]),
        ("4 mixed", vec!["rishi", "samantha", "daniel", "karen"]),
        ("4 women", vec!["samantha", "karen", "moira", "tessa"]),
    ];
    let scenes: Vec<_> = scenes
        .into_iter()
        .flat_map(|(name, voices)| {
            [false, true].map(|overlap| (name, voices.len(), overlap, dialogue(&voices, overlap)))
        })
        .collect();
    for (threshold, shift) in [
        (0.5, 0.1),
        (0.6, 0.1),
        (0.7, 0.1),
        (0.8, 0.1),
        (0.6, 0.2),
        (0.7, 0.2),
        (0.8, 0.2),
        (0.7, 0.3),
    ] {
        let options = [
            ("threshold", json!(threshold)),
            ("windowShift", json!(shift)),
        ];
        let manager = real_models(Some(&catalogue_with(SPEAKERS, &options)));
        let mut diarizer = manager.diarizer(SPEAKERS).unwrap();
        diarizer.load().unwrap();
        let mut line = String::new();
        let (mut total, mut wrong, mut audio) = (0.0, 0, 0);
        let started = Instant::now();
        for (name, people, overlap, scene) in &scenes {
            let turns = diarizer.diarize(&scene.pcm, None, &never()).unwrap();
            let found = turns.iter().map(|t| t.speaker + 1).max().unwrap_or(0) as usize;
            let error = diarization_error(&scene.turns, &turns);
            total += error;
            wrong += usize::from(found != *people);
            audio += ms(scene.pcm.len());
            let mark = if *overlap { "+overlap" } else { "" };
            line += &format!(" | {name}{mark} {found}/{people} {:.1}%", error * 100.0);
        }
        println!(
            "threshold {threshold} shift {shift}: mean {:.1}%, {wrong} wrong counts, {:.0}x{line}",
            total / scenes.len() as f32 * 100.0,
            audio as f32 / 1000.0 / started.elapsed().as_secs_f32()
        );
    }
}

#[test]
#[ignore = "measurement; needs the speaker model"]
fn compare_voice_similarity() {
    let manager = real_models(None);
    let mut embedder = manager.embedder(SPEAKERS).unwrap();
    let voices = ["rishi", "samantha", "daniel", "karen", "moira", "tessa"];
    for seconds in [2, 3, 5, 10] {
        let mut prints = Vec::new();
        for voice in voices {
            for part in ["a", "b", "c"] {
                let pcm = speech(&format!("en-{voice}-{part}")).pcm;
                let clip = &pcm[..pcm.len().min(seconds * RATE)];
                prints.push((voice, embedder.embed(clip, &never()).unwrap().unwrap()));
            }
        }
        let (mut same, mut different) = (vec![], vec![]);
        let mut closest = (0.0, "", "");
        for (i, (a, x)) in prints.iter().enumerate() {
            for (b, y) in &prints[i + 1..] {
                let value = cosine(x, y);
                if a == b {
                    same.push(value);
                } else {
                    different.push(value);
                    if value > closest.0 {
                        closest = (value, a, b);
                    }
                }
            }
        }
        for (name, values) in [("same voice", &same), ("different", &different)] {
            println!(
                "{seconds} s {name}: min {:.2} p5 {:.2} median {:.2} p95 {:.2} max {:.2} (n={})",
                percentile(values, 0.0),
                percentile(values, 0.05),
                percentile(values, 0.5),
                percentile(values, 0.95),
                percentile(values, 1.0),
                values.len()
            );
        }
        println!("  closest different pair: {closest:?}");
    }
}

/// The shipped settings, end to end.
fn speech_works(id: &str) {
    let manager = real_models(None);
    let started = Instant::now();
    manager.validate_activation(id).unwrap();
    println!(
        "== {id}: checksum and test load {:.1} s",
        started.elapsed().as_secs_f32()
    );
    assert!(manager.workers().is_empty(), "validation frees the model");

    let mut speech = manager.speech_to_text(id, true).unwrap();
    let auto = TranscribeOptions::default();
    for (first, second) in [
        ("en-moira-a", "en-tessa-c"),
        ("hi-lekha-a", "hi-lekha-b"),
        ("ta-vani-a", "ta-vani-b"),
    ] {
        let (pcm, said, _, language) = window(first, second);
        let segments = speech.transcribe(&pcm, &auto, &never()).unwrap();
        let (wer, cer) = error_rates(&said, &text(&segments));
        println!(
            "{language}: WER {:.1}% CER {:.1}% {}",
            wer * 100.0,
            cer * 100.0,
            text(&segments)
        );
        assert!(cer < 0.2);
        for s in &segments {
            assert_eq!(s.language.as_deref(), Some(language.as_str()));
            assert!((0.0..=1.0).contains(&s.confidence) && s.confidence > 0.4);
            let joined: String = s.words.iter().map(|w| w.text.as_str()).collect();
            assert_eq!(joined, s.text);
            assert!(s
                .words
                .iter()
                .all(|w| w.start_ms <= w.end_ms && w.end_ms <= ms(pcm.len())));
        }
    }

    // Hindi with English words, and two languages in one window.
    let mixed = clip_of("mix-lekha");
    let segments = speech.transcribe(&mixed.pcm, &auto, &never()).unwrap();
    println!(
        "mixed: said  {}\n       heard {}",
        mixed.text,
        text(&segments)
    );
    let (pcm, said, _, _) = window("en-rishi-b", "hi-lekha-b");
    let segments = speech.transcribe(&pcm, &auto, &never()).unwrap();
    println!(
        "two languages: said  {said}\n               heard {}",
        text(&segments)
    );

    // Nothing is invented for silence, and quiet speech still works.
    assert!(speech
        .transcribe(&silence(10_000), &auto, &never())
        .unwrap()
        .is_empty());
    let hiss: Vec<i16> = (0..RATE * 10)
        .map(|i| (i * 7919 % 81) as i16 - 40)
        .collect();
    println!(
        "hiss only: {:?}",
        text(&speech.transcribe(&hiss, &auto, &never()).unwrap())
    );
    let clip = clip_of("en-daniel-a");
    let quiet: Vec<i16> = clip.pcm.iter().map(|s| s / 40).collect();
    let segments = speech.transcribe(&quiet, &auto, &never()).unwrap();
    assert!(error_rates(&clip.text, &text(&segments)).1 < 0.1);
    let short = speech
        .transcribe(&clip.pcm[..RATE * 7 / 10], &auto, &never())
        .unwrap();
    println!("0.7 s clip: {:?}", text(&short));

    // Cancelling keeps the worker when the model stops by itself.
    let (pcm, ..) = window("en-karen-a", "en-karen-b");
    for delay in [100, 600, 1200] {
        let pid = manager.workers()[0].pid;
        let cancel = never();
        let stop = cancel.clone();
        let handle = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(delay));
            stop.cancel();
            Instant::now()
        });
        let result = speech.transcribe(&pcm, &auto, &cancel);
        let took = handle.join().unwrap().elapsed();
        let kept = manager.workers().first().is_some_and(|w| w.pid == pid);
        println!(
            "cancel after {delay} ms: stopped in {} ms, worker kept {kept}",
            took.as_millis()
        );
        assert_eq!(result.unwrap_err().code, ErrorCode::Cancelled);
        assert!(took.as_millis() < 1500);
        // Also brings back a worker that had to be killed.
        assert!(!speech.transcribe(&pcm, &auto, &never()).unwrap().is_empty());
    }
}

#[test]
#[ignore = "needs the large models"]
fn large_v3_works() {
    speech_works(LARGE);
}

#[test]
#[ignore = "needs the large models"]
fn turbo_works() {
    speech_works(TURBO);
}

#[test]
#[ignore = "needs the speaker model"]
fn speakers_are_separated() {
    let manager = real_models(None);
    let mut diarizer = manager.diarizer(SPEAKERS).unwrap();
    let mut embedder = manager.embedder(SPEAKERS).unwrap();
    let everyone = ["rishi", "samantha", "daniel", "karen"];
    for people in 2..=4 {
        let scene = dialogue(&everyone[..people], true);
        for expected in [None, Some(people as u32), Some(8)] {
            let turns = diarizer.diarize(&scene.pcm, expected, &never()).unwrap();
            let found = turns.iter().map(|t| t.speaker + 1).max().unwrap();
            let error = diarization_error(&scene.turns, &turns);
            println!(
                "{people} people, expected {expected:?}: found {found}, error {:.1}%",
                error * 100.0
            );
            assert_eq!(found as usize, people);
            assert!(error < 0.15);
        }
        let overlapping = |turns: &[SpeakerTurn]| {
            turns
                .windows(2)
                .filter(|w| w[1].start_ms < w[0].end_ms)
                .count()
        };
        let turns = diarizer.diarize(&scene.pcm, None, &never()).unwrap();
        println!(
            "  overlaps: {} real, {} found",
            overlapping(&scene.turns),
            overlapping(&turns)
        );
        assert!(overlapping(&turns) > 0);
    }
    // A ceiling below the real number still gives a usable answer.
    let scene = dialogue(&everyone, false);
    let turns = diarizer.diarize(&scene.pcm, Some(2), &never()).unwrap();
    assert_eq!(turns.iter().map(|t| t.speaker + 1).max(), Some(2));

    for pcm in [silence(0), silence(5), silence(400), silence(5000)] {
        assert!(diarizer
            .diarize(&pcm, Some(4), &never())
            .unwrap()
            .is_empty());
        assert_eq!(embedder.embed(&pcm, &never()).unwrap(), None);
    }
    let short = &speech("en-rishi-a").pcm[..RATE * 2];
    println!(
        "2 s: {:?}",
        diarizer.diarize(short, Some(4), &never()).unwrap()
    );
    let print = embedder.embed(short, &never()).unwrap().unwrap();
    assert!((cosine(&print, &print) - 1.0).abs() < 1e-3);
    assert_eq!(manager.workers().len(), 1, "one process for both");

    // The longest stretch the engine sends.
    let mut long = Vec::new();
    while long.len() < 11 * 60 * RATE {
        long.extend(&scene.pcm);
    }
    long.truncate(11 * 60 * RATE);
    let started = Instant::now();
    let turns = diarizer.diarize(&long, None, &never()).unwrap();
    let spent = started.elapsed().as_secs_f32();
    let people = turns.iter().map(|t| t.speaker + 1).max().unwrap();
    println!(
        "11 minutes: {people} speakers in {spent:.1} s ({:.0}x real time), peak {:.2} GB",
        660.0 / spent,
        manager.workers()[0].peak_memory_bytes as f32 / 1e9
    );
    assert_eq!(people, 4);
}

#[test]
#[ignore = "needs macOS voices"]
fn speech_is_detected_between_silences() {
    let manager = real_models(None);
    let mut vad = manager.vad().unwrap();
    let clip = speech("en-rishi-c");
    let mut pcm = silence(3000);
    pcm.extend(&clip.pcm);
    pcm.extend(silence(4000));
    for (name, scale) in [("normal", 1), ("quiet", 30)] {
        let pcm: Vec<i16> = pcm.iter().map(|s| s / scale).collect();
        let spans = vad.detect(&pcm, &never()).unwrap();
        println!("{name}: {spans:?}");
        assert!((spans[0].start_ms - 3000).abs() < 300);
        assert!((spans.last().unwrap().end_ms - 3000 - ms(clip.pcm.len())).abs() < 600);
        assert!(spans.windows(2).all(|w| w[0].end_ms <= w[1].start_ms));
    }
    let hour = pcm.repeat(10);
    let started = Instant::now();
    vad.detect(&hour, &never()).unwrap();
    println!(
        "{:.0}x real time",
        ms(hour.len()) as f32 / 1000.0 / started.elapsed().as_secs_f32()
    );
}

/// Phrases cut at word starts: (group, expected language, audio).
fn phrases(seconds: usize) -> Vec<(&'static str, String, Vec<i16>)> {
    let mut found = Vec::new();
    let groups = [
        (
            "English",
            vec![
                "en-samantha",
                "en-daniel",
                "en-karen",
                "en-moira",
                "en-tessa",
            ],
        ),
        ("Indian English", vec!["en-rishi"]),
        ("Hindi", vec!["hi-lekha"]),
        ("Tamil", vec!["ta-vani"]),
    ];
    for (group, voices) in groups {
        for voice in &voices {
            for part in ["a", "b", "c"]
                .iter()
                .take(if voice.starts_with("en") { 3 } else { 2 })
            {
                let clip = clip_of(&format!("{voice}-{part}"));
                let step = if voices.len() > 1 { 12 } else { 3 };
                for mark in clip.marks.iter().step_by(step) {
                    let from = mark.start_ms as usize * RATE / 1000;
                    if let Some(pcm) = clip.pcm.get(from..from + seconds * RATE) {
                        found.push((group, clip.language.clone(), pcm.to_vec()));
                    }
                }
            }
        }
    }
    found
}

fn measure_language(id: &str) {
    let manager = real_models(None);
    let mut speech = manager.speech_to_text(id, true).unwrap();
    speech.load().unwrap();
    let ours = ["en", "hi", "ta"].map(String::from);
    println!("== {id}");
    speech
        .detect_language(&phrases(1)[0].2, &ours, &never())
        .unwrap();
    for seconds in [1, 2, 4] {
        let mut groups: Vec<(&str, u32, u32, u32, Vec<f32>)> = Vec::new();
        let mut times = Vec::new();
        for (group, language, pcm) in phrases(seconds) {
            let started = Instant::now();
            let (best, sure) = speech
                .detect_language(&pcm, &ours, &never())
                .unwrap()
                .unwrap();
            times.push(started.elapsed().as_secs_f32() * 1000.0);
            let (open, _) = speech
                .detect_language(&pcm, &[], &never())
                .unwrap()
                .unwrap();
            if groups.last().is_none_or(|g| g.0 != group) {
                groups.push((group, 0, 0, 0, vec![]));
            }
            let row = groups.last_mut().unwrap();
            row.1 += 1;
            row.2 += u32::from(best == language);
            row.3 += u32::from(open == language);
            row.4.push(if best == language { sure } else { 1.0 - sure });
        }
        let shown: Vec<String> = groups
            .iter()
            .map(|(name, n, best, open, sure)| {
                let low = percentile(sure, 0.1);
                format!("{name} {best}/{n} (all languages {open}/{n}, p10 {low:.2})")
            })
            .collect();
        println!(
            "{seconds} s: median {:.0} ms, p90 {:.0} | {}",
            percentile(&times, 0.5),
            percentile(&times, 0.9),
            shown.join(", ")
        );
    }
}

#[test]
#[ignore = "measurement; needs the large models"]
fn languages_of_short_phrases() {
    for id in [LARGE, TURBO] {
        measure_language(id);
    }
}

/// whisper.cpp aborts when it has to align words to very little audio. Odd
/// lengths and cuts through words provoke that.
#[test]
#[ignore = "needs the large models"]
fn odd_lengths_do_not_stop_the_worker() {
    let manager = real_models(None);
    for id in [TURBO, "whisper-small"] {
        let mut speech = manager.speech_to_text(id, true).unwrap();
        let clip = clip_of("en-rishi-b").pcm;
        let hiss: Vec<i16> = (0..RATE * 3)
            .map(|i| (i * 7919 % 2001) as i16 - 1000)
            .collect();
        let options = TranscribeOptions {
            language: Some("en".into()),
            ..Default::default()
        };
        for source in [&clip, &hiss] {
            for step in 0..60 {
                let from = step * 617;
                let length = (step * step * 13 + 160).min(source.len() - from);
                speech
                    .transcribe(&source[from..from + length], &options, &never())
                    .unwrap();
            }
        }
        speech.unload();
    }
}
