//! Speaker diarization and voice embeddings through sherpa-onnx.

use super::{audio, turns, Engine};
use crate::protocol::{LoadSpec, Response, Task};
use md_types::{AppError, ErrorCode, Result, SpeakerTurn, VoiceScale, SAMPLE_RATE};
use serde::Deserialize;
use serde_json::Value;
use sherpa_onnx::{
    FastClusteringConfig, OfflineSpeakerDiarization, OfflineSpeakerDiarizationConfig,
    OfflineSpeakerSegmentationModelConfig, OfflineSpeakerSegmentationPyannoteModelConfig,
    SpeakerEmbeddingExtractor, SpeakerEmbeddingExtractorConfig,
};

/// The performance cores of an M-series chip; more did not help.
const THREADS: i32 = 6;
const MAX_TURN_VOICE_MS: i64 = 8000;
/// Less than this says little about a voice.
const MIN_EMBED: usize = SAMPLE_RATE as usize / 2;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Options {
    /// File names of the two models.
    segmentation: String,
    embedding: String,
    /// Largest cosine distance between two pieces of one voice.
    threshold: f32,
    /// How far the 10 s analysis window moves each step, as a fraction of it.
    window_shift: f32,
    /// Given for a model whose limit above is strict, so that one voice may
    /// get several numbers. They are joined afterwards by what whole voices
    /// sound like, which one limit for short pieces cannot do.
    #[serde(default)]
    voices: Option<VoiceScale>,
}

/// The measure of the model's voice prints.
pub fn scale(value: &Value) -> VoiceScale {
    let options = serde_json::from_value::<Options>(value.clone());
    options.ok().and_then(|o| o.voices).unwrap_or_default()
}

fn options(value: &Value, files: &[String]) -> Result<Options> {
    let bad = || {
        AppError::new(
            ErrorCode::ModelIncompatible,
            "The model's settings are not valid",
        )
    };
    let options: Options = serde_json::from_value(value.clone()).map_err(|_| bad())?;
    let listed = files.contains(&options.segmentation) && files.contains(&options.embedding);
    let sensible = (0.0..2.0).contains(&options.threshold)
        && (0.05..=0.5).contains(&options.window_shift)
        && options.voices.is_none_or(VoiceScale::is_sensible);
    if listed && sensible {
        Ok(options)
    } else {
        Err(bad())
    }
}

pub fn check(value: &Value, files: &[String]) -> Result<()> {
    options(value, files).map(|_| ())
}

fn unusable() -> AppError {
    AppError::new(
        ErrorCode::ModelCorrupted,
        "The speaker model could not be loaded",
    )
    .with_action("Verify or reinstall the model")
}

pub fn load(spec: &LoadSpec) -> Result<Box<dyn Engine>> {
    let options = options(&spec.options, &spec.files)?;
    let path = |name: &str| {
        spec.dir
            .join(name)
            .to_str()
            .map(String::from)
            .ok_or_else(unusable)
    };
    let embedding = SpeakerEmbeddingExtractorConfig {
        model: Some(path(&options.embedding)?),
        num_threads: THREADS,
        debug: false,
        provider: Some("cpu".into()),
    };
    let config = OfflineSpeakerDiarizationConfig {
        segmentation: OfflineSpeakerSegmentationModelConfig {
            pyannote: OfflineSpeakerSegmentationPyannoteModelConfig {
                model: Some(path(&options.segmentation)?),
                window_shift_ratio: options.window_shift,
            },
            num_threads: THREADS,
            debug: false,
            provider: Some("cpu".into()),
        },
        embedding: embedding.clone(),
        clustering: FastClusteringConfig {
            num_clusters: -1,
            threshold: options.threshold,
            compute_confidence: false,
        },
        min_duration_on: 0.2,
        // Joining is left to `turns::tidy`, after wrong labels are corrected.
        min_duration_off: 0.0,
    };
    let diarizer = OfflineSpeakerDiarization::create(&config).ok_or_else(unusable)?;
    let extractor = SpeakerEmbeddingExtractor::create(&embedding).ok_or_else(unusable)?;
    if diarizer.sample_rate() != SAMPLE_RATE as i32 {
        return Err(unusable());
    }
    Ok(Box::new(Speakers {
        diarizer,
        extractor,
        config,
        voices: options.voices,
    }))
}

struct Speakers {
    diarizer: OfflineSpeakerDiarization,
    extractor: SpeakerEmbeddingExtractor,
    config: OfflineSpeakerDiarizationConfig,
    voices: Option<VoiceScale>,
}

impl Engine for Speakers {
    fn run(&mut self, task: Task, pcm: &[i16]) -> Result<Response> {
        match task {
            Task::Diarize { expected_speakers } => {
                Ok(Response::Turns(self.diarize(pcm, expected_speakers)))
            }
            Task::Embed => Ok(Response::Embedding(self.embed(pcm))),
            _ => Err(AppError::internal("This model only separates speakers")),
        }
    }
}

impl Speakers {
    fn diarize(&self, pcm: &[i16], expected: Option<u32>) -> Vec<SpeakerTurn> {
        if pcm.is_empty() || audio::rms(pcm) == 0.0 {
            return vec![];
        }
        let samples = audio::normalised(pcm);
        let limit = pcm.len() as i64 * 1000 / i64::from(SAMPLE_RATE);
        if self.voices.is_some() {
            return self.turns(&samples, limit, expected);
        }
        let turns = self.turns(&samples, limit, None);
        // A stretch may hold fewer people than the meeting, so the expected
        // number is a ceiling, not a target.
        match expected {
            Some(most) if most > 0 && speakers(&turns) > most => {
                let mut exact = self.config.clone();
                exact.clustering.num_clusters = most as i32;
                self.diarizer.set_config(&exact);
                let turns = self.turns(&samples, limit, None);
                self.diarizer.set_config(&self.config);
                turns
            }
            _ => turns,
        }
    }

    fn turns(&self, samples: &[f32], limit: i64, most: Option<u32>) -> Vec<SpeakerTurn> {
        let Some(result) = self.diarizer.process(samples) else {
            return vec![];
        };
        let ms = |seconds: f32| ((f64::from(seconds) * 1000.0).round() as i64).clamp(0, limit);
        let mut turns: Vec<SpeakerTurn> = result
            .sort_by_start_time()
            .into_iter()
            .filter(|s| s.speaker >= 0 && ms(s.end) > ms(s.start))
            .flat_map(|s| {
                let turn = SpeakerTurn {
                    start_ms: ms(s.start),
                    end_ms: ms(s.end),
                    speaker: s.speaker as u32,
                };
                turns::cut(turn, &audio::pauses(samples, turn.start_ms, turn.end_ms))
            })
            .collect();
        turns.sort_by_key(|t| (t.start_ms, t.end_ms));
        let voices: Vec<_> = (0..turns.len())
            .map(|index| self.turn_voice(samples, &turns, index))
            .collect();
        if let Some(scale) = self.voices {
            turns::join_voices(&mut turns, &voices, scale, most);
        }
        turns::correct(&mut turns, &voices, self.voices.unwrap_or_default());
        turns::tidy(turns)
    }

    /// The voice of one turn, from the part where nobody else speaks.
    fn turn_voice(
        &self,
        samples: &[f32],
        turns: &[SpeakerTurn],
        index: usize,
    ) -> Option<turns::Voice> {
        let at = |ms: i64| (ms as usize * SAMPLE_RATE as usize / 1000).min(samples.len());
        let (start_ms, end_ms) = turns::longest_alone(turns, index)?;
        let end_ms = end_ms.min(start_ms + MAX_TURN_VOICE_MS);
        Some(turns::Voice {
            print: self.voice(&samples[at(start_ms)..at(end_ms)])?,
            weight: (end_ms - start_ms) as f32,
        })
    }

    fn embed(&self, pcm: &[i16]) -> Option<Vec<f32>> {
        if pcm.len() < MIN_EMBED || audio::rms(pcm) == 0.0 {
            return None;
        }
        self.voice(&audio::normalised(pcm))
    }

    fn voice(&self, samples: &[f32]) -> Option<Vec<f32>> {
        let stream = self.extractor.create_stream()?;
        stream.accept_waveform(SAMPLE_RATE as i32, samples);
        stream.input_finished();
        if !self.extractor.is_ready(&stream) {
            return None;
        }
        let mut values = self.extractor.compute(&stream)?;
        turns::normalise(&mut values).then_some(values)
    }
}

fn speakers(turns: &[SpeakerTurn]) -> u32 {
    turns.iter().map(|t| t.speaker + 1).max().unwrap_or(0)
}
