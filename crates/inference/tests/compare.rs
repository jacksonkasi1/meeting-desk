//! Compares speech models on the same sentences, through the real workers:
//!
//! MD_WORKERS=<App>/Contents/MacOS MD_LIST=<list.tsv> MD_MODEL=<file or name of a local model> \
//!   MD_LANGUAGES="ta;en;;en+ta" \
//!   cargo test --release -p md-inference --test compare -- --ignored --nocapture
//!
//! Each line of the list is a 16 kHz mono WAV and what is said in it. A setting
//! is one language, several candidates joined by "+", or nothing for any.

use md_inference::ModelManager;
use md_types::*;
use std::path::PathBuf;
use std::time::Instant;

fn pcm(path: &str) -> Vec<i16> {
    let data = std::fs::read(path).unwrap();
    let at = data.windows(4).position(|w| w == b"data").unwrap() + 8;
    let samples = data[at..].as_chunks::<2>().0.iter();
    samples.map(|b| i16::from_le_bytes(*b)).collect()
}

/// Letters only, so that spelling is compared and not punctuation.
fn letters(text: &str) -> Vec<char> {
    let marks = |c: &char| c.is_alphanumeric() || ('\u{900}'..'\u{E00}').contains(c);
    text.to_lowercase().chars().filter(marks).collect()
}

fn distance(a: &[char], b: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut before = std::mem::replace(&mut row[0], i + 1);
        for (j, y) in b.iter().enumerate() {
            let best = (before + usize::from(x != y)).min(row[j].min(row[j + 1]) + 1);
            before = std::mem::replace(&mut row[j + 1], best);
        }
    }
    row[b.len()]
}

#[test]
#[ignore = "needs models and recordings"]
fn compare() {
    let var = |name: &str| std::env::var(name).unwrap_or_default();
    let dir = tempfile::tempdir().unwrap();
    let workers = PathBuf::from(var("MD_WORKERS"));
    let manager =
        ModelManager::new(dir.path().join("models"), workers.join("meeting-desk")).unwrap();
    let (home, wanted) = (PathBuf::from(var("HOME")), var("MD_MODEL"));
    let info = if PathBuf::from(&wanted).is_file() {
        manager.import(&PathBuf::from(&wanted)).unwrap()
    } else {
        let found = manager.local_models(&home).models;
        let model = found
            .iter()
            .find(|m| m.name == wanted)
            .expect("no such model");
        manager.add_local(&home, &model.id).unwrap()
    };
    let none = CancelToken::default();
    let mut speech = manager.speech_to_text(&info.descriptor.id, true).unwrap();
    speech.load().unwrap();
    let list = std::fs::read_to_string(var("MD_LIST")).unwrap();
    for setting in var("MD_LANGUAGES").split(';') {
        let options = match setting.split_once('+') {
            Some(_) => TranscribeOptions {
                candidate_languages: setting.split('+').map(String::from).collect(),
                ..Default::default()
            },
            None => TranscribeOptions {
                language: Some(setting.to_owned()).filter(|s| !s.is_empty()),
                ..Default::default()
            },
        };
        let (mut wrong, mut all, mut sound) = (0, 0, 0);
        let began = Instant::now();
        for line in list.lines() {
            let (file, said) = line.split_once('\t').unwrap();
            let samples = pcm(file);
            sound += samples.len();
            let found = speech.transcribe(&samples, &options, &none).unwrap();
            let text: Vec<&str> = found.iter().map(|s| s.text.trim()).collect();
            let text = text.join(" ");
            let (a, b) = (letters(said), letters(&text));
            wrong += distance(&a, &b);
            all += a.len();
            let language = found.first().and_then(|s| s.language.clone());
            let sure: Vec<String> = found
                .iter()
                .map(|s| format!("{:.2}", s.confidence))
                .collect();
            println!(
                "   {} [{}] {text}",
                language.unwrap_or_else(|| "-".into()),
                sure.join(" ")
            );
        }
        println!(
            "== {} [{}]: {:.1} % of letters wrong, {:.1}x real time",
            info.descriptor.name,
            if setting.is_empty() { "any" } else { setting },
            100.0 * wrong as f32 / all as f32,
            sound as f32 / 16_000.0 / began.elapsed().as_secs_f32()
        );
    }
}
