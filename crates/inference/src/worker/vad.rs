//! Silero voice activity detection through whisper.cpp.

use super::{audio, Engine};
use crate::protocol::{LoadSpec, Response, Task};
use md_types::{AppError, ErrorCode, Result, Span, SAMPLE_RATE};
use serde_json::Value;
use whisper_rs::{WhisperVadContext, WhisperVadContextParams, WhisperVadParams};

pub fn check(options: &Value, files: &[String]) -> Result<()> {
    if options.is_null() && files.len() == 1 {
        Ok(())
    } else {
        Err(unusable())
    }
}

fn unusable() -> AppError {
    AppError::new(
        ErrorCode::ModelCorrupted,
        "The speech detector could not be loaded",
    )
}

pub fn load(spec: &LoadSpec) -> Result<Box<dyn Engine>> {
    let path = spec
        .files
        .first()
        .map(|file| spec.dir.join(file))
        .ok_or_else(unusable)?;
    let mut parameters = WhisperVadContextParams::new();
    // One tiny graph per 32 ms: more threads or the GPU only add overhead.
    parameters.set_n_threads(1);
    let context = WhisperVadContext::new(path.to_str().ok_or_else(unusable)?, parameters)
        .map_err(|_| unusable())?;
    Ok(Box::new(Vad(context)))
}

struct Vad(WhisperVadContext);

impl Engine for Vad {
    fn run(&mut self, task: Task, pcm: &[i16]) -> Result<Response> {
        let Task::DetectSpeech = task else {
            return Err(AppError::internal("This model only detects speech"));
        };
        if pcm.is_empty() {
            return Ok(Response::Spans(vec![]));
        }
        let samples = audio::normalised(pcm);
        let mut parameters = WhisperVadParams::new();
        parameters.set_threshold(0.5);
        parameters.set_min_speech_duration(150);
        parameters.set_min_silence_duration(300);
        // Keeps soft first and last sounds of a phrase.
        parameters.set_speech_pad(120);
        let found = self
            .0
            .segments_from_samples(parameters, &samples)
            .map_err(|_| AppError::internal("Speech detection failed"))?;
        let limit = pcm.len() as i64 * 1000 / i64::from(SAMPLE_RATE);
        let mut spans: Vec<Span> = Vec::new();
        // Times are in hundredths of a second.
        for segment in found {
            let earliest = spans.last().map_or(0, |s| s.end_ms);
            let start_ms = ((segment.start * 10.0) as i64).clamp(earliest.min(limit), limit);
            let end_ms = ((segment.end * 10.0) as i64).clamp(start_ms, limit);
            if end_ms > start_ms {
                spans.push(Span { start_ms, end_ms });
            }
        }
        Ok(Response::Spans(spans))
    }
}
