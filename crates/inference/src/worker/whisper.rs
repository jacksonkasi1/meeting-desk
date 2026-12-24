//! whisper.cpp speech recognition.

use super::{audio, cancelled, words, Engine};
use crate::protocol::{LoadSpec, Response, Task};
use md_types::{AppError, ErrorCode, Result, SpeechSegment, TranscribeOptions, SAMPLE_RATE};
use md_worker_core::hints;
use serde::Deserialize;
use serde_json::Value;
use std::ffi::{c_int, c_void};
use whisper_rs::whisper_rs_sys as sys;
use whisper_rs::{
    DtwMode, DtwModelPreset, DtwParameters, FullParams, SamplingStrategy, WhisperContext,
    WhisperContextParameters, WhisperSegment, WhisperState,
};
use zeroize::Zeroizing;

const MAX_WINDOW: usize = 30 * SAMPLE_RATE as usize;
/// Whisper is unreliable on shorter input, so it is padded with silence.
const MIN_WINDOW: usize = SAMPLE_RATE as usize;
/// No word is shorter; the model would only invent one.
const SHORTEST_MS: i64 = 100;
const THREADS: c_int = 4;
/// Just below the library's own limit of 220. At this point it keeps the text
/// up to the last timestamp and continues from there; at its own limit it
/// treats the text as a failure and repeats part of it.
const MAX_TOKENS: c_int = 214;
/// A segment this long had no timestamp to continue from.
const CROWDED: c_int = 200;
const TAIL: usize = 50;
const MIN_CONTEXT: usize = 256;
const CERTAIN: f32 = 0.99;
/// Tells the library to encode all 30 s.
const FULL_CONTEXT: c_int = 0;
/// Half the usual 30 s. Twice as quick; with less, short phrases come out
/// wrong or repeated.
const DRAFT_CONTEXT: c_int = 768;
const MIN_SPLIT: usize = 4 * SAMPLE_RATE as usize;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct Options {
    /// 1 is greedy decoding.
    beam_size: u8,
    /// Which attention heads align words to audio, by model family. Without
    /// it, word times come from the model's timestamp tokens.
    alignment: Option<Alignment>,
    /// Faster, but cannot be combined with `alignment`.
    flash_attention: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            beam_size: 1,
            alignment: None,
            flash_attention: true,
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Alignment {
    LargeV3,
    LargeV3Turbo,
    #[serde(rename = "small")]
    Small,
}

fn options(value: &Value) -> Result<Options> {
    let options: Options = if value.is_null() {
        Options::default()
    } else {
        serde_json::from_value(value.clone()).map_err(|_| bad_options())?
    };
    let conflict = options.alignment.is_some() && options.flash_attention;
    if !(1..=8).contains(&options.beam_size) || conflict {
        return Err(bad_options());
    }
    Ok(options)
}

fn bad_options() -> AppError {
    AppError::new(
        ErrorCode::ModelIncompatible,
        "The model's settings are not valid",
    )
}

pub fn check(value: &Value, files: &[String]) -> Result<()> {
    options(value)?;
    if files.len() == 1 {
        Ok(())
    } else {
        Err(bad_options())
    }
}

pub fn load(spec: &LoadSpec) -> Result<Box<dyn Engine>> {
    let options = options(&spec.options)?;
    let file = spec.files.first().ok_or_else(bad_options)?;
    let mut parameters = WhisperContextParameters::new();
    parameters
        .use_gpu(spec.gpu)
        .flash_attn(options.flash_attention);
    if let Some(alignment) = options.alignment {
        let model_preset = match alignment {
            Alignment::LargeV3 => DtwModelPreset::LargeV3,
            Alignment::LargeV3Turbo => DtwModelPreset::LargeV3Turbo,
            Alignment::Small => DtwModelPreset::Small,
        };
        parameters.dtw_parameters(DtwParameters {
            mode: DtwMode::ModelPreset { model_preset },
            // The default can be too small for a dense 30 s window, and the
            // library aborts when it runs out.
            dtw_mem_size: 384 * 1024 * 1024,
        });
    }
    let unusable = |_| {
        AppError::new(
            ErrorCode::ModelCorrupted,
            "The speech model could not be loaded",
        )
        .with_action("Verify or reinstall the model")
    };
    let context =
        WhisperContext::new_with_params(spec.dir.join(file), parameters).map_err(unusable)?;
    let state = context.create_state().map_err(unusable)?;
    Ok(Box::new(Whisper {
        gpu: spec.gpu && metal_available(),
        context,
        state,
        options,
    }))
}

/// Listing the devices is what makes ggml compile its Metal code.
pub fn warm_gpu() {
    // SAFETY: fills ggml's device registry, which loading a model does anyway.
    unsafe { sys::ggml_backend_dev_count() };
}

/// whisper.cpp silently uses the CPU when Metal cannot start.
fn metal_available() -> bool {
    // SAFETY: a lookup in ggml's device registry, filled while loading.
    unsafe {
        !sys::ggml_backend_dev_by_type(sys::ggml_backend_dev_type_GGML_BACKEND_DEVICE_TYPE_GPU)
            .is_null()
            || !sys::ggml_backend_dev_by_type(
                sys::ggml_backend_dev_type_GGML_BACKEND_DEVICE_TYPE_IGPU,
            )
            .is_null()
    }
}

struct Whisper {
    context: WhisperContext,
    state: WhisperState,
    options: Options,
    gpu: bool,
}

unsafe extern "C" fn abort_requested(_: *mut c_void) -> bool {
    cancelled()
}

/// Aligning words to audio needs more than 7 encoder positions of 20 ms; with
/// fewer the library aborts the process. The two callbacks below keep it from
/// ever advancing by, or continuing with, less than this.
const LEAST_POSITIONS: c_int = 8;

/// Forbids ending the first part of the text within the first 160 ms.
unsafe extern "C" fn forbid_tiny_steps(
    context: *mut sys::whisper_context,
    _: *mut sys::whisper_state,
    _: *const sys::whisper_token_data,
    _: c_int,
    logits: *mut f32,
    _: *mut c_void,
) {
    // Position 0 stays allowed: it only opens a segment.
    let first = sys::whisper_token_beg(context) + 1;
    for token in first..first + LEAST_POSITIONS - 1 {
        *logits.add(token as usize) = f32::NEG_INFINITY;
    }
}

/// Stops, keeping the text so far, when next to nothing is left.
unsafe extern "C" fn enough_left(
    _: *mut sys::whisper_context,
    state: *mut sys::whisper_state,
    _: *mut c_void,
) -> bool {
    let segments = sys::whisper_full_n_segments_from_state(state);
    if segments == 0 {
        return true;
    }
    let done = sys::whisper_full_get_segment_t1_from_state(state, segments - 1);
    i64::from(sys::whisper_n_len_from_state(state)) - done >= i64::from(2 * LEAST_POSITIONS)
}

impl Engine for Whisper {
    fn run(&mut self, task: Task, pcm: &[i16]) -> Result<Response> {
        match task {
            Task::Transcribe(options) => self.transcribe(pcm, &options).map(Response::Segments),
            // It always reads a whole window, so it cannot follow speech.
            Task::Listen { .. } => Ok(Response::Line(None)),
            Task::DetectLanguage(candidates) => self
                .detect_language(pcm, &candidates)
                .map(Response::Language),
            _ => Err(AppError::internal("This model only transcribes")),
        }
    }

    fn gpu(&self) -> bool {
        self.gpu
    }
}

impl Whisper {
    fn transcribe(
        &mut self,
        pcm: &[i16],
        request: &TranscribeOptions,
    ) -> Result<Vec<SpeechSegment>> {
        if pcm.len() > MAX_WINDOW {
            return Err(AppError::new(
                ErrorCode::InvalidInput,
                "Audio window is too long",
            ));
        }
        let duration_ms = milliseconds(pcm.len());
        if duration_ms < SHORTEST_MS || audio::is_silent(pcm, 0, duration_ms) {
            return Ok(vec![]);
        }
        let samples = samples(pcm);
        let language = self.language(&samples, request)?;
        let context = if request.draft {
            phrase_context(samples.len()).max(DRAFT_CONTEXT)
        } else {
            FULL_CONTEXT
        };
        let hints = hints::usable(&request.hints);
        let mut found = self.decode(pcm, &samples, language, context, &hints)?;
        found.retain(|s| !hints::is_echo(&s.text, &hints));
        Ok(found)
    }

    fn decode(
        &mut self,
        pcm: &[i16],
        samples: &[f32],
        language: &'static str,
        audio_context: c_int,
        hints: &[String],
    ) -> Result<Vec<SpeechSegment>> {
        let mut parameters = self.parameters(language);
        parameters.set_audio_ctx(audio_context);
        if !hints.is_empty() {
            parameters.set_initial_prompt(&hints::joined(hints));
        }
        self.state.full(parameters, samples).map_err(failed)?;
        let crowded = self.state.as_iter().any(|s| s.n_tokens() >= CROWDED);
        if crowded && pcm.len() >= 2 * MIN_SPLIT {
            // Hindi, Tamil and others need many tokens per word, and dense
            // speech can outgrow what the model writes in one go. The excess
            // would be lost or repeated.
            let cut = audio::quietest(pcm, pcm.len() / 3, pcm.len() * 2 / 3);
            let (first, second) = pcm.split_at(cut);
            let mut segments =
                self.decode(first, &self::samples(first), language, FULL_CONTEXT, hints)?;
            let offset = milliseconds(cut);
            for mut segment in self.decode(
                second,
                &self::samples(second),
                language,
                FULL_CONTEXT,
                hints,
            )? {
                segment.start_ms += offset;
                segment.end_ms += offset;
                for word in &mut segment.words {
                    word.start_ms += offset;
                    word.end_ms += offset;
                }
                segments.push(segment);
            }
            return Ok(segments);
        }

        let duration_ms = milliseconds(pcm.len());
        let mut segments = Vec::new();
        for segment in self.state.as_iter() {
            let found = self.convert(&segment, language, duration_ms);
            // Whisper invents phrases for silence; keep only what has sound.
            segments.extend(found.filter(|s| !audio::is_silent(pcm, s.start_ms, s.end_ms)));
        }
        Ok(segments)
    }

    fn language(&mut self, samples: &[f32], request: &TranscribeOptions) -> Result<&'static str> {
        if !self.context.is_multilingual() {
            return Ok("en");
        }
        if let Some(code) = &request.language {
            return known(code)
                .and_then(whisper_rs::get_lang_str)
                .ok_or_else(|| AppError::new(ErrorCode::InvalidInput, "Unsupported language"));
        }
        let (id, _) = self.recognise(samples, &request.candidate_languages)?;
        whisper_rs::get_lang_str(id).ok_or_else(|| failed(()))
    }

    fn detect_language(
        &mut self,
        pcm: &[i16],
        candidates: &[String],
    ) -> Result<Option<(String, f32)>> {
        if pcm.len() > MAX_WINDOW {
            return Err(AppError::new(
                ErrorCode::InvalidInput,
                "Audio window is too long",
            ));
        }
        if pcm.is_empty() || audio::is_silent(pcm, 0, milliseconds(pcm.len())) {
            return Ok(None);
        }
        if !self.context.is_multilingual() {
            return Ok(Some(("en".into(), 1.0)));
        }
        let samples = samples(pcm);
        let (id, probability) = self.recognise(&samples, candidates)?;
        Ok(whisper_rs::get_lang_str(id).map(|code| (code.to_string(), probability)))
    }

    /// Encoding only the phrase is several times quicker and recognises English
    /// reliably, but takes Tamil and some Hindi for English with moderate
    /// certainty. Anything short of certain gets the full 30 s.
    fn recognise(&mut self, samples: &[f32], candidates: &[String]) -> Result<(c_int, f32)> {
        let context = phrase_context(samples.len());
        if context < 1000 {
            let found = self.likeliest(samples, candidates, context)?;
            if Some(found.0) == known("en") && found.1 >= CERTAIN {
                return Ok(found);
            }
        }
        self.likeliest(samples, candidates, FULL_CONTEXT)
    }

    /// The best candidate and its share of the probability of all candidates.
    fn likeliest(
        &mut self,
        samples: &[f32],
        candidates: &[String],
        audio_context: c_int,
    ) -> Result<(c_int, f32)> {
        let mut ids: Vec<c_int> = candidates.iter().filter_map(|code| known(code)).collect();
        ids.sort_unstable();
        ids.dedup();
        if let [only] = ids[..] {
            return Ok((only, 1.0));
        }
        if ids.is_empty() {
            ids = (0..=whisper_rs::get_lang_max_id()).collect();
        }
        // The library offers no direct way to set the audio context for
        // detection. A run over 100 ms, its minimum, computes the spectrogram
        // of all samples, stores the context and stops before the encoder.
        let mut prepare = self.parameters("en");
        prepare.set_audio_ctx(audio_context);
        prepare.set_duration_ms(100);
        prepare.set_token_timestamps(false);
        self.state.full(prepare, samples).map_err(failed)?;
        let (_, likely) = self
            .state
            .lang_detect(0, THREADS as usize)
            .map_err(failed)?;
        let score = |id: c_int| likely.get(id as usize).copied().unwrap_or(0.0);
        let total: f32 = ids.iter().map(|id| score(*id)).sum();
        let best = ids
            .into_iter()
            .max_by(|a, b| score(*a).total_cmp(&score(*b)));
        let best = best.ok_or_else(|| failed(()))?;
        Ok((
            best,
            if total > 0.0 {
                score(best) / total
            } else {
                0.0
            },
        ))
    }

    fn parameters(&self, language: &'static str) -> FullParams<'static, 'static> {
        let strategy = match self.options.beam_size {
            1 => SamplingStrategy::Greedy { best_of: 5 },
            size => SamplingStrategy::BeamSearch {
                beam_size: size.into(),
                patience: -1.0,
            },
        };
        let mut p = FullParams::new(strategy);
        p.set_n_threads(THREADS);
        p.set_language(Some(language));
        p.set_translate(false);
        // Earlier text makes repetition loops spread from window to window.
        p.set_no_context(true);
        p.set_suppress_blank(true);
        p.set_suppress_nst(true);
        // Retry at a higher temperature when text is repetitive or unlikely.
        p.set_temperature(0.0);
        p.set_temperature_inc(0.2);
        p.set_entropy_thold(2.4);
        p.set_logprob_thold(-1.0);
        p.set_no_speech_thold(0.6);
        p.set_max_tokens(MAX_TOKENS);
        p.set_token_timestamps(true);
        p.set_print_progress(false);
        p.set_print_realtime(false);
        p.set_print_timestamps(false);
        p.set_print_special(false);
        // SAFETY: the callback reads two atomics and ignores its argument.
        // The crate's safe wrapper casts its closure to the wrong type.
        unsafe { p.set_abort_callback(Some(abort_requested)) };
        if self.options.alignment.is_some() {
            // SAFETY: both only read the state and write to the logits given.
            unsafe {
                p.set_filter_logits_callback(Some(forbid_tiny_steps));
                p.set_start_encoder_callback(Some(enough_left));
            }
        }
        p
    }

    fn convert(
        &self,
        segment: &WhisperSegment<'_>,
        language: &str,
        duration_ms: i64,
    ) -> Option<SpeechSegment> {
        let start_ms = (segment.start_timestamp() * 10).clamp(0, duration_ms);
        let end_ms = (segment.end_timestamp() * 10).clamp(start_ms, duration_ms);
        let first_special = self.context.token_eot();
        let mut tokens = Vec::new();
        for index in 0..segment.n_tokens() {
            let Some(token) = segment.get_token(index) else {
                continue;
            };
            let data = token.token_data();
            if data.id >= first_special {
                continue;
            }
            let aligned = self.options.alignment.is_some() && data.t_dtw >= 0;
            tokens.push(words::Token {
                bytes: token.to_bytes().unwrap_or_default().to_vec(),
                start_ms: if aligned {
                    data.t_dtw * 10
                } else {
                    data.t0 * 10
                },
                end_ms: data.t1 * 10,
                probability: data.p,
            });
        }
        if tokens.is_empty() {
            return None;
        }
        let confidence = tokens.iter().map(|t| t.probability).sum::<f32>() / tokens.len() as f32;
        let mut words = words::merge(&tokens, language);
        if self.options.alignment.is_some() {
            words::end_at_next_start(&mut words, end_ms);
        }
        words::tidy(&mut words, duration_ms);
        let text: String = words.iter().map(|w| w.text.as_str()).collect();
        if text.trim().is_empty() {
            return None;
        }
        Some(SpeechSegment {
            start_ms,
            end_ms,
            text,
            language: Some(language.to_string()),
            words,
            no_speech_probability: segment.no_speech_probability(),
            confidence,
        })
    }
}

/// Encoder positions, 50 per second, for a phrase plus the silence that ends
/// it. The encoder's cost grows with this number.
fn phrase_context(samples: usize) -> c_int {
    let needed = samples * 50 / SAMPLE_RATE as usize + TAIL;
    needed.next_multiple_of(64).clamp(MIN_CONTEXT, 1500) as c_int
}

fn milliseconds(samples: usize) -> i64 {
    samples as i64 * 1000 / i64::from(SAMPLE_RATE)
}

fn samples(pcm: &[i16]) -> Zeroizing<Vec<f32>> {
    let samples = audio::normalised(pcm);
    if samples.len() >= MIN_WINDOW {
        return samples;
    }
    let mut padded = Zeroizing::new(Vec::with_capacity(MIN_WINDOW));
    padded.extend_from_slice(&samples);
    padded.resize(MIN_WINDOW, 0.0);
    padded
}

/// Accepts "en" and regional forms such as "en-IN".
fn known(code: &str) -> Option<c_int> {
    let primary = code.split(['-', '_']).next()?.to_ascii_lowercase();
    // The lookup also accepts full names, and panics on a NUL byte.
    let plain = (2..=3).contains(&primary.len()) && primary.bytes().all(|b| b.is_ascii_lowercase());
    plain.then(|| whisper_rs::get_lang_id(&primary)).flatten()
}

fn failed<E>(_: E) -> AppError {
    AppError::internal("Transcription failed for part of the audio")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn options_are_checked() {
        let file = ["model.bin".to_string()];
        assert!(check(&Value::Null, &file).is_ok());
        let good = json!({"beamSize": 2, "alignment": "large-v3", "flashAttention": false});
        assert!(check(&good, &file).is_ok());
        for bad in [
            json!({"beamSize": 0}),
            json!({"alignment": "large-v3"}),
            json!({"x": 1}),
        ] {
            assert!(check(&bad, &file).is_err(), "{bad}");
        }
        assert!(check(&Value::Null, &[]).is_err());
    }

    #[test]
    fn language_codes() {
        assert_eq!(known("en-IN"), known("en"));
        assert!(known("ta").is_some());
        assert_eq!(known("english"), None);
        assert_eq!(known("e\0"), None);
        assert_eq!(known(""), None);
    }
}
