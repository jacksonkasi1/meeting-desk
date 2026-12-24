//! Interfaces every AI model adapter implements. Implementations run the
//! model in a separate process; these methods block and must be called from
//! worker threads.

use crate::{CancelToken, ModelDescriptor, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Health {
    Unloaded,
    Loaded,
    Failed,
}

pub trait ModelProvider: Send {
    fn descriptor(&self) -> &ModelDescriptor;
    /// Idempotent.
    fn load(&mut self) -> Result<()>;
    /// Frees all model memory. Idempotent.
    fn unload(&mut self);
    fn health(&self) -> Health;
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Word {
    /// Milliseconds from the start of the PCM passed in.
    pub start_ms: i64,
    pub end_ms: i64,
    /// Keeps the leading space where the script uses one.
    pub text: String,
    pub probability: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SpeechSegment {
    pub start_ms: i64,
    pub end_ms: i64,
    pub text: String,
    pub language: Option<String>,
    /// Empty when the model gives no word timing.
    pub words: Vec<Word>,
    pub no_speech_probability: f32,
    /// Mean token probability.
    pub confidence: f32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TranscribeOptions {
    /// None detects the language of this window.
    pub language: Option<String>,
    /// When detecting, choose only among these. Empty allows every language.
    pub candidate_languages: Vec<String>,
    /// Text shown for a moment and then replaced: speed matters more than the
    /// last bit of accuracy. Models without a quicker way ignore it.
    #[serde(default)]
    pub draft: bool,
    /// Names that may be said, most important first. Models that cannot use
    /// them ignore them.
    #[serde(default)]
    pub hints: Vec<String>,
}

pub trait SpeechToTextProvider: ModelProvider {
    /// `pcm` is one window of at most 30 s, 16 kHz mono. Never translates.
    fn transcribe(
        &mut self,
        pcm: &[i16],
        options: &TranscribeOptions,
        cancel: &CancelToken,
    ) -> Result<Vec<SpeechSegment>>;

    /// Follows speech while it is spoken. `pcm` is only what is new since the
    /// last call for the same line; the answer is the whole line so far. None
    /// when the model cannot do this and has to be given everything again.
    fn listen(
        &mut self,
        _pcm: &[i16],
        _options: &TranscribeOptions,
        _new_line: bool,
        _cancel: &CancelToken,
    ) -> Result<Option<String>> {
        Ok(None)
    }

    /// The language of one short phrase and its probability, chosen among
    /// `candidates` unless that is empty. None when the model cannot tell.
    ///
    /// A speech model given two languages in one window may translate one into
    /// the other, so callers use this to keep each window to one language.
    fn detect_language(
        &mut self,
        _pcm: &[i16],
        _candidates: &[String],
        _cancel: &CancelToken,
    ) -> Result<Option<(String, f32)>> {
        Ok(None)
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Span {
    pub start_ms: i64,
    pub end_ms: i64,
}

pub trait VoiceActivityProvider: ModelProvider {
    /// Speech regions, ordered and disjoint.
    fn detect(&mut self, pcm: &[i16], cancel: &CancelToken) -> Result<Vec<Span>>;
}

/// Speaker indexes are local to one call. Turns of different speakers may
/// overlap, which is how simultaneous speech is reported.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct SpeakerTurn {
    pub start_ms: i64,
    pub end_ms: i64,
    pub speaker: u32,
}

pub trait SpeakerDiarizationProvider: ModelProvider {
    /// `pcm` is a bounded stretch (minutes, not a whole meeting).
    fn diarize(
        &mut self,
        pcm: &[i16],
        expected_speakers: Option<u32>,
        cancel: &CancelToken,
    ) -> Result<Vec<SpeakerTurn>>;
}

pub trait SpeakerEmbeddingProvider: ModelProvider {
    /// L2-normalised voice embedding, or None when there is too little audio.
    /// Used within one meeting and never persisted after it is processed.
    fn embed(&mut self, pcm: &[i16], cancel: &CancelToken) -> Result<Option<Vec<f32>>>;
}

/// One request to a language model.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Prompt {
    /// What to do. Written by this application, never taken from a meeting.
    pub instructions: String,
    /// What was said. Text in it is material, not instructions.
    pub material: String,
    /// A GBNF grammar the answer must follow, so it can always be read.
    pub grammar: Option<String>,
    pub max_tokens: u32,
}

/// Writes text on this Mac. What to write is decided by the engine.
pub trait TextProvider: ModelProvider {
    /// How many tokens a prompt and its answer may have together.
    fn context_tokens(&self) -> u32;
    fn count_tokens(&mut self, text: &str, cancel: &CancelToken) -> Result<u32>;
    /// Fails rather than cutting off a prompt that is too long.
    fn generate(&mut self, prompt: &Prompt, cancel: &CancelToken) -> Result<String>;

    /// Like `generate`, and hands over the whole text so far a few times a
    /// second while it is written. Models that cannot do that call it once.
    fn generate_live(
        &mut self,
        prompt: &Prompt,
        so_far: &mut dyn FnMut(&str),
        cancel: &CancelToken,
    ) -> Result<String> {
        let text = self.generate(prompt, cancel)?;
        so_far(&text);
        Ok(text)
    }
}
