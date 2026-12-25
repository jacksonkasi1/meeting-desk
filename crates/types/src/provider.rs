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

    /// What still belongs to the line that ended before, when its last word was
    /// cut in two. Each part is told once.
    fn rest_of_line(&mut self) -> Option<String> {
        None
    }

    /// Waits for the words of everything it was given. What comes for a line
    /// that has ended is then its rest.
    fn finish_words(&mut self, _cancel: &CancelToken) -> Result<()> {
        Ok(())
    }

    /// Before somebody begins anew: words that came too late are dropped.
    fn forget_words(&mut self) {}

    /// Whether an unfinished line may be given again and again to show it
    /// sooner. False where each time costs the person money.
    fn may_repeat(&self) -> bool {
        true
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

/// How alike the voice prints of one model come out. Every model has its own
/// measure: what is one person for one model are two for another. All limits
/// in the application are on the measure of the default model, and likenesses
/// of other models are brought onto it with [`Self::apply`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VoiceScale {
    /// The most alike two different people sound, as cosine similarity.
    pub strangers: f32,
    /// From here on two samples are of one person.
    pub same: f32,
}

impl Default for VoiceScale {
    fn default() -> Self {
        Self {
            strangers: 0.3,
            same: 0.55,
        }
    }
}

impl VoiceScale {
    pub fn apply(self, likeness: f32) -> f32 {
        let usual = Self::default();
        if self == usual {
            return likeness;
        }
        let step = (usual.same - usual.strangers) / (self.same - self.strangers);
        (usual.strangers + (likeness - self.strangers) * step).max(-1.0)
    }

    pub fn is_sensible(self) -> bool {
        0.0 < self.strangers && self.strangers + 0.05 <= self.same && self.same < 1.0
    }
}

/// Pictures that go along with one request, and their bytes together. An app
/// may send a request back in one line, and lines have a limit.
pub const MOST_PICTURES: usize = 6;
pub const MOST_PICTURE_BYTES: u64 = 8 * 1024 * 1024;
/// What one picture takes of the room for text, whatever its size: a careful
/// guess, because models count differently and make large ones smaller.
pub const PICTURE_TOKENS: u32 = 3000;

/// A picture for a model to look at. What it shows is material, like
/// [`Prompt::material`].
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromptPicture {
    /// What the material calls it, such as "[4]".
    pub label: String,
    pub media_type: String,
    pub data: Vec<u8>,
}

/// Without what it shows, so that it cannot end up in a log.
impl std::fmt::Debug for PromptPicture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "PromptPicture({} bytes)", self.data.len())
    }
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
    /// Only for a model that [sees them](TextProvider::sees_pictures).
    #[serde(default)]
    pub pictures: Vec<PromptPicture>,
}

/// Writes text on this Mac. What to write is decided by the engine.
pub trait TextProvider: ModelProvider {
    /// How many tokens a prompt and its answer may have together.
    fn context_tokens(&self) -> u32;
    fn count_tokens(&mut self, text: &str, cancel: &CancelToken) -> Result<u32>;
    /// Known once the model is loaded.
    fn sees_pictures(&self) -> bool {
        false
    }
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

/// Whether a text is looked for or looked through. Models treat them apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MeaningOf {
    Question,
    Passage,
}

/// Turns texts into vectors whose dot product says how close their meanings
/// are. They hold what was said in another form, so they are stored like it.
pub trait MeaningProvider: ModelProvider {
    /// One vector of [`MEANING_SIZE`] and length 1 for each text, in order.
    /// What a text has beyond the model's limit is left out.
    fn meanings(
        &mut self,
        texts: &[String],
        of: MeaningOf,
        cancel: &CancelToken,
    ) -> Result<Vec<Vec<f32>>>;
}

/// Numbers kept of each vector. The first ones say most.
pub const MEANING_SIZE: usize = 256;

#[cfg(test)]
mod picture_tests {
    use super::*;

    #[test]
    fn a_prompt_can_be_printed_without_its_pictures() {
        let picture = PromptPicture {
            label: "secret".into(),
            media_type: "image/png".into(),
            data: vec![7; 3],
        };
        assert_eq!(format!("{picture:?}"), "PromptPicture(3 bytes)");
    }
}
