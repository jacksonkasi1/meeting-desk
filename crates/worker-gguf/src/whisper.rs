//! Whisper models in GGUF format. Whisper always writes something, in some
//! language, whatever it hears. How sure it is tells which language was
//! really spoken and which text is invented.

use crate::engine::{unusable, MIN_MS};
use crate::whisper_session::{Reading, Session};
use md_types::{AppError, ErrorCode, Result, SpeechSegment, TranscribeOptions};
use md_worker_core::language::Languages;
use md_worker_core::protocol::{Response, Task};
use md_worker_core::{audio, hints, Engine};
use std::collections::VecDeque;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;

/// Text less sure than this is a guess.
const GUESS: f32 = -1.0;
/// A second or two says little, and room noise lasts no longer. Measured:
/// real words -0.7 and up, noise read as words mostly below -0.9.
const SHORT_MS: i64 = 3_000;
const SHORT_GUESS: f32 = -0.8;
/// Probably no speech at all, and no confident text either.
const NO_SPEECH: f32 = 0.6;
const DOUBTFUL: f32 = -0.5;
/// The same words over and over.
const LOOP: f32 = 2.4;
/// Each language costs one reading, so only a few are compared.
const MOST_COMPARED: usize = 3;
/// Turns the difference between two readings into a probability. Measured on
/// 14 Tamil-English sentences: the right language was always surer, by 0.12
/// at least.
const SHARPNESS: f32 = 4.0;
/// Recognising the language reads the text too, and the same sound is asked
/// for again right after.
const REMEMBERED: usize = 128;

struct Whisper {
    session: Session,
    languages: Languages,
    gpu: bool,
    file_bytes: u64,
    recent: VecDeque<(u64, Option<String>, Reading)>,
}

pub fn load(path: &Path, gpu: bool, known: Vec<String>) -> Result<Box<dyn Engine>> {
    if known.is_empty() {
        return Err(unusable());
    }
    let session = Session::open(path, gpu)?;
    let detects = known.len() > 1;
    Ok(Box::new(Whisper {
        gpu: session.gpu(),
        session,
        languages: Languages::new(known, detects),
        file_bytes: std::fs::metadata(path).map_or(0, |m| m.len()),
        recent: VecDeque::new(),
    }))
}

impl Engine for Whisper {
    fn run(&mut self, task: Task, pcm: &[i16]) -> Result<Response> {
        match task {
            // It always reads a whole window, so it cannot follow speech.
            Task::Listen { .. } => Ok(Response::Line(None)),
            Task::Transcribe(options) => self.transcribe(pcm, &options).map(Response::Segments),
            Task::DetectLanguage(candidates) => {
                let found = self.recognise(pcm, &candidates, &[])?;
                Ok(Response::Language(found.map(|(l, p, _)| (l, p))))
            }
            _ => Err(AppError::internal("This model cannot do that")),
        }
    }

    fn gpu(&self) -> bool {
        self.gpu
    }

    fn mapped_bytes(&self) -> u64 {
        self.file_bytes
    }
}

impl Whisper {
    fn transcribe(
        &mut self,
        pcm: &[i16],
        options: &TranscribeOptions,
    ) -> Result<Vec<SpeechSegment>> {
        let candidates = &options.candidate_languages;
        let hints = &options.hints;
        let hint = self
            .languages
            .choose(options.language.as_deref(), candidates)?;
        let (language, reading) = match hint {
            Some(hint) if !is_empty(pcm) => (self.languages.plain(&hint), {
                self.read(pcm, Some(&hint), hints)?
            }),
            Some(_) => return Ok(vec![]),
            None => match self.recognise(pcm, candidates, hints)? {
                Some((language, _, reading)) => (language, reading),
                None => return Ok(vec![]),
            },
        };
        let length_ms = milliseconds(pcm);
        let mut found = segments(reading, &language, length_ms);
        found.retain(|s| !hints::is_echo(&s.text, hints));
        Ok(found)
    }

    /// The language spoken, how likely that is, and the text in it.
    fn recognise(
        &mut self,
        pcm: &[i16],
        candidates: &[String],
        hints: &[String],
    ) -> Result<Option<(String, f32, Reading)>> {
        if is_empty(pcm) {
            return Ok(None);
        }
        let mut possible: Vec<String> = candidates
            .iter()
            .filter_map(|c| self.languages.find_allowed(c, &[]))
            .collect();
        possible.sort_unstable();
        possible.dedup();
        if possible.is_empty() && !candidates.is_empty() {
            return Err(AppError::new(
                ErrorCode::ModelIncompatible,
                "The chosen speech model does not understand these languages",
            ));
        }
        if (1..=MOST_COMPARED).contains(&possible.len()) {
            let mut read = Vec::with_capacity(possible.len());
            for language in possible {
                let reading = self.read(pcm, Some(&language), hints)?;
                read.push((self.languages.plain(&language), reading));
            }
            return Ok(surest(read));
        }
        let mut reading = self.read(pcm, None, hints)?;
        let mut language = reading.language.clone().unwrap_or_default();
        if let Some(better) = self.languages.correction(&language, candidates) {
            reading = self.read(pcm, Some(&better), hints)?;
            language = better;
        }
        let likely = if reading.rows.is_empty() {
            0.0
        } else {
            reading.sure.exp()
        };
        Ok((!language.is_empty()).then(|| (self.languages.plain(&language), likely, reading)))
    }

    fn read(&mut self, pcm: &[i16], language: Option<&str>, hints: &[String]) -> Result<Reading> {
        let mut hasher = DefaultHasher::new();
        pcm.hash(&mut hasher);
        hints.hash(&mut hasher);
        let sound = hasher.finish();
        let known = self.recent.iter().find(|(s, l, r)| {
            *s == sound
                && (l.as_deref() == language
                    || r.language.as_deref() == language && language.is_some())
        });
        if let Some((_, _, reading)) = known {
            return Ok(reading.clone());
        }
        let reading = self
            .session
            .read(&audio::normalised(pcm), language, hints)?;
        if self.recent.len() == REMEMBERED {
            self.recent.pop_front();
        }
        self.recent
            .push_back((sound, language.map(str::to_owned), reading.clone()));
        Ok(reading)
    }
}

fn milliseconds(pcm: &[i16]) -> i64 {
    (pcm.len() * 1000 / md_types::SAMPLE_RATE as usize) as i64
}

fn is_empty(pcm: &[i16]) -> bool {
    let length_ms = milliseconds(pcm);
    length_ms < MIN_MS || audio::is_silent(pcm, 0, length_ms)
}

/// Forced into the wrong language, Whisper translates or writes nonsense, and
/// is less sure of it.
fn surest(read: Vec<(String, Reading)>) -> Option<(String, f32, Reading)> {
    let weight = |r: &Reading| {
        if r.rows.is_empty() || r.repetition > LOOP {
            0.0
        } else {
            (SHARPNESS * r.sure).exp()
        }
    };
    let total: f32 = read.iter().map(|(_, r)| weight(r)).sum();
    let (language, reading) = read
        .into_iter()
        .max_by(|(_, a), (_, b)| weight(a).total_cmp(&weight(b)))?;
    let likely = if total > 0.0 {
        weight(&reading) / total
    } else {
        0.0
    };
    Some((language, likely, reading))
}

fn is_invented(r: &Reading, length_ms: i64) -> bool {
    let least = if length_ms < SHORT_MS {
        SHORT_GUESS
    } else {
        GUESS
    };
    r.sure < least || r.repetition > LOOP || (r.no_speech > NO_SPEECH && r.sure < DOUBTFUL)
}

fn segments(reading: Reading, language: &str, length_ms: i64) -> Vec<SpeechSegment> {
    if is_invented(&reading, length_ms) {
        return vec![];
    }
    let confidence = reading.sure.exp().clamp(0.0, 1.0);
    let last = reading.rows.len().saturating_sub(1);
    let rows = reading.rows.into_iter().enumerate();
    rows.map(|(i, row)| {
        let start_ms = row.start_ms.clamp(0, length_ms);
        // Without times, one row stands for the whole window.
        let end = if i == last && row.end_ms <= row.start_ms {
            length_ms
        } else {
            row.end_ms
        };
        SpeechSegment {
            start_ms,
            end_ms: end.clamp(start_ms, length_ms),
            text: row.text,
            language: Some(language.to_owned()),
            words: vec![],
            no_speech_probability: reading.no_speech,
            confidence,
        }
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::whisper_session::Row;

    fn reading(sure: f32) -> Reading {
        Reading {
            rows: vec![Row {
                start_ms: 0,
                end_ms: 900,
                text: "words".into(),
            }],
            sure,
            ..Default::default()
        }
    }

    #[test]
    fn the_surer_language_is_the_one_spoken() {
        let read = |en, ta| surest(vec![("en".into(), reading(en)), ("ta".into(), reading(ta))]);
        let (language, likely, _) = read(-0.75, -0.12).unwrap();
        assert_eq!(language, "ta");
        assert!(likely > 0.9);
        let (language, likely, _) = read(-0.25, -0.62).unwrap();
        assert_eq!(language, "en");
        assert!(likely > 0.8);
        // Nearly alike: the speech around it has to decide.
        assert!(read(-0.5, -0.45).unwrap().1 < 0.6);
    }

    #[test]
    fn a_loop_never_wins() {
        let mut looping = reading(-0.1);
        looping.repetition = 9.0;
        let found = surest(vec![("ta".into(), looping), ("en".into(), reading(-0.6))]);
        assert_eq!(found.unwrap().0, "en");
    }

    #[test]
    fn invented_text_is_left_out() {
        assert!(is_invented(&reading(-1.4), 20_000));
        assert!(!is_invented(&reading(-0.9), 20_000));
        assert!(is_invented(&reading(-0.9), 1_000));
        assert!(!is_invented(&reading(-0.6), 1_000));
        let mut quiet = reading(-0.6);
        quiet.no_speech = 0.8;
        assert!(is_invented(&quiet, 1_000));
        assert_eq!(segments(reading(-0.2), "ta", 1_000).len(), 1);
    }
}
