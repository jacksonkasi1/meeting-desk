//! Measures every speech model found in the test models folder. The numbers in
//! the catalogue and in docs/model-management.md come from here.
//!
//! cargo build -p md-worker-gguf
//! cargo test -p md-inference --test speech_models -- --ignored --nocapture --test-threads=1
//!
//! MD_TEST_ONLY=<id> measures one model. MD_TEST_SCENE=<path without
//! extension> adds a recording: <path>.wav at 16 kHz and <path>.ref with
//! tab-separated start, end, speaker and text.

mod support;

use md_inference::ModelManager;
use md_types::*;
use std::time::{Duration, Instant};
use support::*;

fn text(segments: &[SpeechSegment]) -> String {
    segments.iter().map(|s| s.text.as_str()).collect()
}

fn only(language: &str) -> TranscribeOptions {
    TranscribeOptions {
        language: Some(language.into()),
        ..Default::default()
    }
}

fn check(segments: &[SpeechSegment], length: i64, words: bool) {
    for s in segments {
        assert!(0 <= s.start_ms && s.start_ms <= s.end_ms && s.end_ms <= length);
        assert!((0.0..=1.0).contains(&s.confidence));
        assert_eq!(!s.words.is_empty(), words, "word times as the list says");
        if words {
            let joined: String = s.words.iter().map(|w| w.text.as_str()).collect();
            assert_eq!(joined, s.text);
        }
    }
}

fn measure(manager: &ModelManager, model: &ModelDescriptor) {
    let auto = TranscribeOptions::default();
    let mut speech = manager.speech_to_text(&model.id, true).unwrap();
    let started = Instant::now();
    speech.load().unwrap();
    let load = started.elapsed().as_secs_f32();
    println!("\n== {} (load {load:.1} s)", model.id);

    let clip = speech_clip("en-rishi-a");
    speech
        .transcribe(&clip[..RATE * 5], &auto, &never())
        .unwrap();
    let mut waits = Vec::new();
    let mut live = Vec::new();
    for voice in ["rishi", "samantha", "daniel", "karen", "moira"] {
        let clip = speech_clip(&format!("en-{voice}-b"));
        let started = Instant::now();
        speech
            .transcribe(&clip[..RATE * 5], &auto, &never())
            .unwrap();
        waits.push(started.elapsed().as_secs_f32());
        let started = Instant::now();
        speech
            .transcribe(&clip[..RATE * 3], &auto, &never())
            .unwrap();
        live.push(started.elapsed().as_secs_f32());
    }

    let windows = [
        ("en-rishi-a", "en-rishi-b"),
        ("en-samantha-a", "en-samantha-b"),
        ("en-daniel-b", "en-daniel-c"),
        ("en-karen-a", "en-karen-c"),
        ("hi-lekha-a", "hi-lekha-b"),
        ("ta-vani-a", "ta-vani-b"),
    ];
    let (mut audio, mut spent) = (0.0, 0.0);
    let (mut errors, mut signed) = (Vec::new(), Vec::new());
    let mut rates = Vec::new();
    for (first, second) in windows {
        let (pcm, said, truth, language) = window(first, second);
        if !model.languages.contains(&language) {
            continue;
        }
        let started = Instant::now();
        let found = speech.transcribe(&pcm, &only(&language), &never()).unwrap();
        spent += started.elapsed().as_secs_f32();
        audio += pcm.len() as f32 / RATE as f32;
        check(&found, ms(pcm.len()), model.word_timestamps);
        let (wer, cer) = error_rates(&said, &text(&found));
        rates.push(format!("{language} {:.0}/{:.0}", wer * 100.0, cer * 100.0));
        let words: Vec<Word> = found.iter().flat_map(|s| s.words.clone()).collect();
        for error in start_errors(&truth, &words) {
            errors.push(error.abs() as f32);
            signed.push(error as f32);
        }
        let heard = speech.transcribe(&pcm, &auto, &never()).unwrap();
        let unsaid =
            |s: &SpeechSegment| s.language.is_some() && s.language.as_ref() != Some(&language);
        if heard.iter().any(unsaid) || text(&heard) != text(&found) {
            let took_for: Vec<_> = heard.iter().map(|s| s.language.clone()).collect();
            println!(
                "   {language} by itself is taken for {took_for:?}: {}",
                text(&heard)
            );
        }
    }
    println!(
        "   3 s phrase: median {:.2} s | 5 s phrase: median {:.2} s, slowest {:.2} s | {:.1}x real time | {:.2} GB",
        percentile(&live, 0.5),
        percentile(&waits, 0.5),
        percentile(&waits, 1.0),
        audio / spent,
        manager.workers()[0].peak_memory_bytes as f32 / 1e9
    );
    println!(
        "   word/character errors %: {} | word starts: median {:.0} ms, p90 {:.0} ms, bias {:.0} (n={})",
        rates.join(", "),
        percentile(&errors, 0.5),
        percentile(&errors, 0.9),
        percentile(&signed, 0.5),
        errors.len()
    );
    if model.languages.iter().any(|l| l == "hi") {
        let (pcm, ..) = window("en-rishi-b", "hi-lekha-b");
        println!(
            "   two languages: {}",
            text(&speech.transcribe(&pcm, &auto, &never()).unwrap())
        );
    }

    let quiet = speech.transcribe(&silence(1000), &auto, &never()).unwrap();
    assert!(quiet.is_empty());
    let hiss: Vec<i16> = (0..RATE * 5).map(|i| (i * 7919 % 81) as i16 - 40).collect();
    let hiss = speech.transcribe(&hiss, &auto, &never()).unwrap();
    let short = speech
        .transcribe(&clip[..RATE * 6 / 10], &auto, &never())
        .unwrap();
    let tiny = speech
        .transcribe(&clip[..RATE / 100], &auto, &never())
        .unwrap();
    println!(
        "   hiss {:?}, 0.6 s {:?}, 10 ms {:?}",
        text(&hiss),
        text(&short),
        text(&tiny)
    );
    if !model.languages.iter().any(|l| l == "ta") && model.runtime != "whisper.cpp" {
        let error = speech.transcribe(&clip, &only("ta"), &never()).unwrap_err();
        assert_eq!(error.code, ErrorCode::ModelIncompatible);
    }

    let (pcm, ..) = window("en-karen-a", "en-karen-b");
    let cancel = never();
    let stop = cancel.clone();
    let pid = manager.workers()[0].pid;
    let stopper = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(60));
        stop.cancel();
        Instant::now()
    });
    let result = speech.transcribe(&pcm, &auto, &cancel);
    let took = stopper.join().unwrap().elapsed().as_millis();
    let kept = manager.workers().first().is_some_and(|w| w.pid == pid);
    println!(
        "   cancelled: {} after {took} ms, worker kept {kept}",
        result.is_err()
    );
    assert!(took < 1500);
    scene(speech.as_mut(), model);
}

fn speech_clip(id: &str) -> Vec<i16> {
    support::speech(id).pcm
}

/// Phrase by phrase, as the application does for models without word times.
fn scene(speech: &mut dyn SpeechToTextProvider, model: &ModelDescriptor) {
    let Some(base) = std::env::var_os("MD_TEST_SCENE") else {
        return;
    };
    let base = std::path::PathBuf::from(base);
    let wav = std::fs::read(base.with_extension("wav")).unwrap();
    let pcm: Vec<i16> = wav[44..]
        .as_chunks()
        .0
        .iter()
        .map(|b| i16::from_le_bytes(*b))
        .collect();
    let at = |s: f32| ((s * RATE as f32) as usize).min(pcm.len());
    let (mut said, mut heard) = (String::new(), String::new());
    let mut spent = 0.0;
    for line in std::fs::read_to_string(base.with_extension("ref"))
        .unwrap()
        .lines()
    {
        let part: Vec<&str> = line.split('\t').collect();
        let (start, end): (f32, f32) = (part[0].parse().unwrap(), part[1].parse().unwrap());
        let phrase = &pcm[at(start - 0.15)..at(end + 0.15)];
        let started = Instant::now();
        let found = speech.transcribe(phrase, &TranscribeOptions::default(), &never());
        spent += started.elapsed().as_secs_f32();
        let found = text(&found.unwrap());
        println!("     {}", found.trim());
        let latin = part[3].is_ascii();
        if latin || model.languages.iter().any(|l| l == "hi") {
            said += &format!(" {}", part[3]);
            heard += &format!(" {found}");
        }
    }
    let (wer, cer) = error_rates(&said, &heard);
    println!(
        "   scene: {:.1}% words, {:.1}% characters wrong, {:.1}x real time",
        wer * 100.0,
        cer * 100.0,
        pcm.len() as f32 / RATE as f32 / spent
    );
}

#[test]
#[ignore = "measurement; needs the speech models"]
fn every_speech_model_works() {
    let manager = real_models(None);
    let wanted = std::env::var("MD_TEST_ONLY").ok();
    for info in manager.models(&Settings::default()) {
        let model = info.descriptor;
        let chosen = wanted.as_ref().is_none_or(|w| *w == model.id);
        let ready = info.status == ModelStatus::Installed;
        if chosen && ready && model.purpose == ModelPurpose::SpeechToText {
            measure(&manager, &model);
        }
    }
}
