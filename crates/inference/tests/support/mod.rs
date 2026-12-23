//! Synthetic speech with known words, times and speakers. macOS voices are
//! clean and evenly paced, so results on them say nothing about accuracy in
//! real meetings; they show that the pipeline works and compare settings.
#![allow(dead_code)] // Each test binary uses its own part.

use md_inference::ModelManager;
use md_types::{CancelToken, ModelStatus, SpeakerTurn, Word};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const RATE: usize = 16_000;
pub const WORKER: &str = env!("CARGO_BIN_EXE_md-worker");

pub fn crate_dir() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// Next to the test binaries, so nothing generated lands in the repository.
fn scratch(name: &str) -> PathBuf {
    Path::new(WORKER).ancestors().nth(2).unwrap().join(name)
}

pub fn never() -> CancelToken {
    CancelToken::default()
}

#[derive(Deserialize)]
struct Clip {
    id: String,
    language: String,
    text: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mark {
    pub word: String,
    pub start_ms: i64,
}

pub struct Speech {
    pub language: String,
    pub text: String,
    pub pcm: Vec<i16>,
    pub marks: Vec<Mark>,
}

/// Generates the clips on first use. Needs the macOS voices they name.
pub fn speech(id: &str) -> Speech {
    static ONCE: std::sync::Once = std::sync::Once::new();
    let fixtures = crate_dir().join("tests/fixtures");
    let out = scratch("speech-fixtures");
    ONCE.call_once(|| {
        if !out.join("mix-lekha.json").exists() {
            std::fs::create_dir_all(&out).unwrap();
            let tool = out.join("speak");
            let built = Command::new("swiftc")
                .args(["-O", "-o"])
                .args([&tool, &fixtures.join("speak.swift")])
                .status()
                .unwrap();
            assert!(built.success());
            let args = [&fixtures.join("speech.json"), &out];
            assert!(Command::new(&tool).args(args).status().unwrap().success());
        }
    });
    let clips: Vec<Clip> =
        serde_json::from_slice(&std::fs::read(fixtures.join("speech.json")).unwrap()).unwrap();
    let clip = clips.into_iter().find(|c| c.id == id).expect("clip");
    let bytes = std::fs::read(out.join(format!("{id}.pcm"))).expect("voice not installed");
    let marks = std::fs::read(out.join(format!("{id}.json"))).unwrap();
    Speech {
        language: clip.language,
        text: clip.text,
        pcm: bytes
            .as_chunks()
            .0
            .iter()
            .map(|b| i16::from_le_bytes(*b))
            .collect(),
        marks: serde_json::from_slice(&marks).unwrap(),
    }
}

/// The catalogue as shipped, with changes to the options of one model.
pub fn catalogue_with(id: &str, options: &[(&str, serde_json::Value)]) -> String {
    let text = std::fs::read(crate_dir().join("catalogue.json")).unwrap();
    let mut list: serde_json::Value = serde_json::from_slice(&text).unwrap();
    let entry = list
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|e| e["id"] == id)
        .unwrap();
    for (key, value) in options {
        entry["options"][key] = value.clone();
    }
    list.to_string()
}

/// A manager whose models come from MD_TEST_MODELS, or `dev-models` beside
/// the repository. Files are cloned, not copied, on APFS.
pub fn real_models(catalogue: Option<&str>) -> ModelManager {
    let source = std::env::var_os("MD_TEST_MODELS")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate_dir().join("../../../dev-models"));
    let root = scratch("test-models");
    let exe = PathBuf::from(WORKER);
    let manager = match catalogue {
        Some(json) => ModelManager::with_catalogue(root.clone(), exe, json),
        None => ModelManager::new(root.clone(), exe),
    }
    .unwrap();
    static IMPORT: std::sync::Once = std::sync::Once::new();
    IMPORT.call_once(|| {
        if !root.join("whisper-large-v3").exists() {
            manager.import(&source).expect("models to test with");
        }
        // Models added to the folder since.
        for model in manager.models(&Default::default()) {
            if let [file] = &model.descriptor.files[..] {
                let path = source.join(&file.name);
                if model.status == ModelStatus::NotInstalled && path.exists() {
                    manager.import(&path).expect("a listed model");
                }
            }
        }
    });
    manager
}

pub fn silence(ms: usize) -> Vec<i16> {
    vec![0; ms * RATE / 1000]
}

pub fn ms(samples: usize) -> i64 {
    (samples * 1000 / RATE) as i64
}

/// Two clips of a voice in one window, with pauses, and the true word starts.
pub fn window(first: &str, second: &str) -> (Vec<i16>, String, Vec<(String, i64)>, String) {
    let (a, b) = (speech(first), speech(second));
    let mut pcm = silence(700);
    let mut truth = Vec::new();
    for clip in [&a, &b] {
        let offset = ms(pcm.len());
        for mark in &clip.marks {
            truth.push((plain(&mark.word).concat(), offset + mark.start_ms));
        }
        pcm.extend(&clip.pcm);
        pcm.extend(silence(900));
    }
    pcm.truncate(30 * RATE);
    (pcm, format!("{} {}", a.text, b.text), truth, a.language)
}

/// Lower case without punctuation; numbers as the speaker said them.
pub fn plain(text: &str) -> Vec<String> {
    let text = text
        .to_lowercase()
        .replace("12%", "twelve percent")
        .replace('%', " percent");
    text.split(|c: char| c.is_whitespace() || c == '-')
        .map(|w| {
            w.chars()
                .filter(|c| c.is_alphanumeric() || is_mark(*c))
                .collect::<String>()
        })
        .filter(|w| !w.is_empty())
        .collect()
}

fn is_mark(c: char) -> bool {
    ('\u{0900}'..='\u{0963}').contains(&c) || ('\u{0B80}'..='\u{0BFF}').contains(&c)
}

fn distance<T: PartialEq>(a: &[T], b: &[T]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let best = (corner + usize::from(x != y))
                .min(row[j] + 1)
                .min(row[j + 1] + 1);
            corner = std::mem::replace(&mut row[j + 1], best);
        }
    }
    row[b.len()]
}

/// (word error rate, character error rate)
pub fn error_rates(said: &str, heard: &str) -> (f32, f32) {
    let (a, b) = (plain(said), plain(heard));
    let words = distance(&a, &b) as f32 / a.len() as f32;
    let (a, b): (Vec<char>, Vec<char>) =
        (a.concat().chars().collect(), b.concat().chars().collect());
    (words, distance(&a, &b) as f32 / a.len() as f32)
}

/// Signed start error in ms for every word found in both, in order.
pub fn start_errors(truth: &[(String, i64)], words: &[Word]) -> Vec<i64> {
    let heard: Vec<(String, i64)> = words
        .iter()
        .map(|w| (plain(&w.text).concat(), w.start_ms))
        .collect();
    let mut errors = Vec::new();
    let mut from = 0;
    for (word, start) in truth {
        // A match further than two seconds away is another instance.
        let found = heard[from..]
            .iter()
            .position(|(h, at)| h == word && (at - start).abs() < 2000);
        if let Some(skip) = found.filter(|s| *s < 6) {
            errors.push(heard[from + skip].1 - start);
            from += skip + 1;
        }
    }
    errors
}

pub fn percentile(values: &[f32], p: f32) -> f32 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f32::total_cmp);
    sorted
        .get(((sorted.len().max(1) - 1) as f32 * p).round() as usize)
        .copied()
        .unwrap_or(f32::NAN)
}

pub struct Dialogue {
    pub pcm: Vec<i16>,
    pub turns: Vec<SpeakerTurn>,
}

/// Voices take turns sentence by sentence. Every fourth turn starts before the
/// previous one ends when `overlap` is set.
pub fn dialogue(voices: &[&str], overlap: bool) -> Dialogue {
    let mut queues: Vec<Vec<Vec<i16>>> = voices.iter().map(|v| sentences(v)).collect();
    let mut mixed: Vec<i32> = vec![0; RATE / 2];
    let mut turns = Vec::new();
    let mut count = 0;
    while queues.iter().any(|q| !q.is_empty()) {
        for (speaker, queue) in queues.iter_mut().enumerate() {
            if queue.is_empty() {
                continue;
            }
            let part = queue.remove(0);
            count += 1;
            let start = if overlap && count % 4 == 0 {
                mixed.len() - RATE
            } else {
                mixed.len() + RATE * 3 / 10
            };
            mixed.resize(mixed.len().max(start + part.len()), 0);
            part.iter()
                .enumerate()
                .for_each(|(i, s)| mixed[start + i] += i32::from(*s));
            turns.push(SpeakerTurn {
                start_ms: ms(start),
                end_ms: ms(start + part.len()),
                speaker: speaker as u32,
            });
        }
    }
    let pcm = mixed
        .iter()
        .enumerate()
        // A little room noise, as absolute silence never happens.
        .map(|(i, s)| {
            (s + ((i * 7919 + i / 3 * 104_729) % 41) as i32 - 20).clamp(-32768, 32767) as i16
        })
        .collect();
    Dialogue { pcm, turns }
}

fn sentences(voice: &str) -> Vec<Vec<i16>> {
    ["a", "b", "c"]
        .iter()
        .flat_map(|part| {
            let clip = speech(&format!("en-{voice}-{part}"));
            let mut cuts = vec![0];
            cuts.extend(
                clip.marks
                    .windows(2)
                    .filter(|w| w[0].word.ends_with(['.', '?']) && w[1].start_ms > 0)
                    .map(|w| w[1].start_ms as usize * RATE / 1000),
            );
            cuts.push(clip.pcm.len());
            cuts.windows(2)
                .map(|c| trim(&clip.pcm[c[0]..c[1]]).to_vec())
                .collect::<Vec<_>>()
        })
        .collect()
}

fn trim(pcm: &[i16]) -> &[i16] {
    let loud = |s: &i16| s.unsigned_abs() > 150;
    let start = pcm.iter().position(loud).unwrap_or(0);
    let end = pcm.iter().rposition(loud).map_or(pcm.len(), |i| i + 1);
    &pcm[start..end]
}

/// Diarization error rate in 10 ms steps, overlap included and no collar.
pub fn diarization_error(truth: &[SpeakerTurn], found: &[SpeakerTurn]) -> f32 {
    let end = truth
        .iter()
        .chain(found)
        .map(|t| t.end_ms)
        .max()
        .unwrap_or(0);
    let active = |turns: &[SpeakerTurn], at: i64| -> Vec<u32> {
        let mut now: Vec<u32> = turns
            .iter()
            .filter(|t| t.start_ms <= at && at < t.end_ms)
            .map(|t| t.speaker)
            .collect();
        now.sort_unstable();
        now.dedup();
        now
    };
    let frames: Vec<_> = (0..end / 10)
        .map(|f| (active(truth, f * 10), active(found, f * 10)))
        .collect();
    let count = |turns: &[SpeakerTurn]| turns.iter().map(|t| t.speaker + 1).max().unwrap_or(0);
    let (people, labels) = (count(truth) as usize, count(found) as usize);
    let mut both = vec![vec![0usize; labels]; people];
    for (real, guess) in &frames {
        for r in real {
            guess
                .iter()
                .for_each(|g| both[*r as usize][*g as usize] += 1);
        }
    }
    let correct = best_match(&both, &mut vec![false; labels], 0);
    let spoken: usize = frames.iter().map(|(r, _)| r.len()).sum();
    let errors: usize = frames
        .iter()
        .map(|(r, g)| r.len().max(g.len()))
        .sum::<usize>()
        - correct;
    errors as f32 / spoken as f32
}

fn best_match(both: &[Vec<usize>], used: &mut Vec<bool>, person: usize) -> usize {
    if person == both.len() {
        return 0;
    }
    let mut best = best_match(both, used, person + 1);
    for label in 0..used.len() {
        if !used[label] {
            used[label] = true;
            best = best.max(both[person][label] + best_match(both, used, person + 1));
            used[label] = false;
        }
    }
    best
}

pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}
