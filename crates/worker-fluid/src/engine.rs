//! Answers the application's requests with a model of FluidVoice.

use crate::native;
use crate::words::{spell, Said};
use md_types::{
    AppError, ErrorCode, Result, SpeakerTurn, SpeechSegment, TranscribeOptions, SAMPLE_RATE,
};
use md_worker_core::fluid::Kind;
use md_worker_core::language::Languages;
use md_worker_core::protocol::{LoadSpec, Response, Task};
use md_worker_core::{audio, cancelled, fluid, on_cancel, sandbox, Engine};
use serde::Deserialize;
use std::path::Path;
use zeroize::{Zeroize, Zeroizing};

/// Less sound than this holds no word.
const MIN_MS: i64 = 100;
/// The engine's word for "listen for yourself".
const AUTO: &str = "auto";
/// The engine's sign that a line has not changed.
const SAME: &str = "\0";

pub fn load(spec: &LoadSpec) -> Result<Box<dyn Engine>> {
    let kind = fluid::options(&spec.options)?.kind;
    let folder = spec.dir.to_str().ok_or_else(unreadable)?;
    native::load(kind.key(), folder)?;
    // Core ML finishes preparing a model with its first use, and nothing can
    // be written after loading.
    let silence = [0.0; SAMPLE_RATE as usize];
    match kind {
        Kind::Cohere2 => {}
        Kind::Nemotron3Speakers => drop(native::turns::<Vec<Turn>>(&silence)?),
        _ => drop(native::transcribe::<Said>(&silence, AUTO)?),
    }
    on_cancel(|| {
        if cancelled() {
            native::cancel();
        }
    });
    let known = kind.languages().iter().map(|l| (*l).into()).collect();
    Ok(Box::new(Fluid {
        // It hears which language is spoken but does not say, and among many
        // it guesses badly. So a wish for several gets the first it knows.
        languages: Languages::new(known, false),
        gpu: matches!(kind, Kind::Cohere2 | Kind::Nemotron3Speakers),
        line: Zeroizing::default(),
        gain: 1.0,
    }))
}

/// Prepares a model package while it is added. Afterwards it loads without
/// writing anything, as a confined worker must.
pub fn compile(package: &Path, target: &Path) -> Result<()> {
    let path = |p: &Path| p.to_str().map(String::from).ok_or_else(unreadable);
    let (from, to) = (path(package)?, path(target)?);
    sandbox::enter_to_prepare(package, target)?;
    native::compile(&from, &to)
}

fn unreadable() -> AppError {
    AppError::new(ErrorCode::ModelCorrupted, "The model could not be read")
}

struct Fluid {
    languages: Languages,
    gpu: bool,
    /// What was last heard of the open line, and its volume.
    line: Zeroizing<String>,
    gain: f32,
}

#[derive(Deserialize)]
struct Turn {
    speaker: u32,
    start: f32,
    end: f32,
}

impl Engine for Fluid {
    fn run(&mut self, task: Task, pcm: &[i16]) -> Result<Response> {
        if cancelled() {
            return Err(AppError::cancelled());
        }
        match task {
            Task::Transcribe(options) => Ok(Response::Segments(self.transcribe(pcm, &options)?)),
            Task::Listen { options, new_line } => {
                Ok(Response::Line(self.listen(pcm, &options, new_line)?))
            }
            Task::DetectLanguage(_) => Ok(Response::Language(None)),
            Task::Diarize { .. } => Ok(Response::Turns(turns(pcm)?)),
            Task::Embed => Ok(Response::Embedding(None)),
            Task::DetectSpeech | Task::Write(_) | Task::CountTokens(_) | Task::Meanings { .. } => {
                Err(AppError::internal("This model cannot do that"))
            }
        }
    }

    fn gpu(&self) -> bool {
        self.gpu
    }
}

impl Fluid {
    fn language(&self, options: &TranscribeOptions) -> Result<String> {
        let (wanted, candidates) = (options.language.as_deref(), &options.candidate_languages);
        if wanted.is_none() && candidates.is_empty() {
            return Ok(self.languages.only().unwrap_or_else(|| AUTO.into()));
        }
        let chosen = self.languages.choose(wanted, candidates)?;
        Ok(chosen.unwrap_or_else(|| AUTO.into()))
    }

    fn transcribe(
        &mut self,
        pcm: &[i16],
        options: &TranscribeOptions,
    ) -> Result<Vec<SpeechSegment>> {
        let language = self.language(options)?;
        let length_ms = length_ms(pcm);
        if length_ms < MIN_MS || audio::is_silent(pcm, 0, length_ms) {
            return Ok(vec![]);
        }
        let mut said: Said = native::transcribe(&audio::normalised(pcm), &language)?;
        let words = spell(&said, length_ms);
        said.words.iter_mut().for_each(|w| w.text.zeroize());
        let text = said.text.trim().to_owned();
        said.text.zeroize();
        if text.is_empty() {
            return Ok(vec![]);
        }
        let sure = words.iter().map(|w| w.probability).sum::<f32>() / words.len().max(1) as f32;
        Ok(vec![SpeechSegment {
            start_ms: words.first().map_or(0, |w| w.start_ms),
            end_ms: words.last().map_or(length_ms, |w| w.end_ms),
            text,
            language: Some(language).filter(|l| l != AUTO),
            no_speech_probability: 0.0,
            confidence: if words.is_empty() { 0.5 } else { sure },
            words,
        }])
    }

    fn listen(
        &mut self,
        pcm: &[i16],
        options: &TranscribeOptions,
        new_line: bool,
    ) -> Result<Option<String>> {
        let language = self.language(options)?;
        if new_line {
            self.line.zeroize();
            // The volume stays the same until the line ends.
            self.gain = audio::gain_for(pcm);
        }
        let mut samples = Zeroizing::new(Vec::with_capacity(pcm.len()));
        let louder = |s: &i16| (f32::from(*s) / 32768.0 * self.gain).clamp(-1.0, 1.0);
        samples.extend(pcm.iter().map(louder));
        let heard: Option<String> = native::listen(&samples, &language, new_line)?;
        Ok(heard.map(|text| {
            if text != SAME {
                self.line = Zeroizing::new(text);
            }
            self.line.to_string()
        }))
    }
}

fn turns(pcm: &[i16]) -> Result<Vec<SpeakerTurn>> {
    let limit = length_ms(pcm);
    if limit < MIN_MS || audio::is_silent(pcm, 0, limit) {
        return Ok(vec![]);
    }
    let found: Vec<Turn> = native::turns(&audio::normalised(pcm))?;
    let ms = |seconds: f32| ((f64::from(seconds) * 1000.0).round() as i64).clamp(0, limit);
    let mut seen: Vec<u32> = vec![];
    let turns = found.into_iter().filter(|t| ms(t.end) > ms(t.start));
    Ok(turns
        .map(|t| {
            // Numbered in the order they speak, without gaps.
            let speaker = seen.iter().position(|s| *s == t.speaker);
            let speaker = speaker.unwrap_or_else(|| {
                seen.push(t.speaker);
                seen.len() - 1
            });
            SpeakerTurn {
                start_ms: ms(t.start),
                end_ms: ms(t.end),
                speaker: speaker as u32,
            }
        })
        .collect())
}

fn length_ms(pcm: &[i16]) -> i64 {
    pcm.len() as i64 * 1000 / i64::from(SAMPLE_RATE)
}
