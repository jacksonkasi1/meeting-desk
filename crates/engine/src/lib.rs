//! Recording sessions, the processing queue, alignment and retention. See
//! docs/architecture.md.

// So that unit tests can use the fake models of `tests/support`.
#[cfg(test)]
extern crate self as md_engine;

pub mod align;
mod ask;
mod assistant;
pub mod calls;
mod dictation;
mod dictionary;
pub mod duplicates;
mod earlier;
mod echo;
mod engine;
pub mod languages;
mod later;
mod learn;
mod legible;
pub mod live;
mod pauses;
mod pictures;
pub mod pipeline;
mod queue;
pub mod reader;
pub mod retention;
mod session;
pub mod sound;
pub mod speakers;
mod storage;
mod text;
mod turns;
mod voice;
pub mod voices;
pub mod windows;
mod writer;

pub use dictation::{again_in as dictation_again_in, Dictated, DictationEvent};
pub use engine::{Engine, Event, Events};
pub use learn::{changed_words, corrected_word, Change};
pub use live::supported as live_supported;

use md_types::*;

/// Enough to keep two heavy models loaded.
const AMPLE_MEMORY: u64 = 48 << 30;

/// Where the pipeline gets its models. The engine never names one.
pub trait Providers: Send + Sync {
    fn speech(&self, id: &str, gpu: bool) -> Result<Box<dyn SpeechToTextProvider>>;
    fn diarizer(&self, id: &str) -> Result<Box<dyn SpeakerDiarizationProvider>>;
    fn embedder(&self, id: &str) -> Result<Box<dyn SpeakerEmbeddingProvider>>;
    fn vad(&self) -> Result<Box<dyn VoiceActivityProvider>>;

    /// Fails without loading anything when the model is not installed.
    fn text(&self, _id: &str, _gpu: bool) -> Result<Box<dyn TextProvider>> {
        Err(AppError::new(
            ErrorCode::ModelMissing,
            "This model is not installed.",
        ))
    }

    /// A model that is not on this Mac. Only to be asked for one that a
    /// person chose: what it is given leaves the Mac.
    fn online(&self, _model: &OnlineModel) -> Result<Box<dyn TextProvider>> {
        Err(AppError::new(
            ErrorCode::ModelMissing,
            "This model is not available.",
        ))
    }

    /// A voice service that a person chose, with their own key if it needs
    /// one: the sound it is given leaves the Mac.
    fn voice(
        &self,
        _service: VoiceService,
        _key: Option<zeroize::Zeroizing<String>>,
    ) -> Result<Box<dyn SpeechToTextProvider>> {
        Err(AppError::new(
            ErrorCode::ModelMissing,
            "This voice service is not available.",
        ))
    }

    /// Fails without loading anything when the model is not installed.
    fn meaning(&self, _id: &str, _gpu: bool) -> Result<Box<dyn MeaningProvider>> {
        Err(AppError::new(
            ErrorCode::ModelMissing,
            "This model is not installed.",
        ))
    }

    /// Whether [`Self::embedder`] can compare voices. Some models only tell
    /// apart the people within one stretch.
    fn knows_voices(&self, _id: &str) -> bool {
        true
    }

    /// The measure of the voice prints [`Self::embedder`] gives.
    fn voice_scale(&self, _id: &str) -> VoiceScale {
        VoiceScale::default()
    }

    /// Whether the voice of Codex should wait, started, for the next words.
    fn keep_voice_ready(&self, _wanted: bool) {}

    /// Whether this speech model may be given sound now. An online one only as
    /// long as it is chosen.
    fn may_hear(&self, _id: &str) -> bool {
        true
    }

    /// Installed speech models, for choosing one quick enough for live words.
    fn installed_speech(&self) -> Vec<ModelDescriptor> {
        vec![]
    }

    /// Called before the diarizer loads. Two heavy models stay resident only
    /// on machines with memory to spare.
    fn release_speech(&self, speech: &mut dyn SpeechToTextProvider, settings: &Settings) {
        if settings.idle_unload_seconds == 0 || total_memory() < AMPLE_MEMORY {
            speech.unload();
        }
    }
}

impl Providers for md_inference::ModelManager {
    fn speech(&self, id: &str, gpu: bool) -> Result<Box<dyn SpeechToTextProvider>> {
        self.speech_to_text(id, gpu)
    }
    fn diarizer(&self, id: &str) -> Result<Box<dyn SpeakerDiarizationProvider>> {
        self.diarizer(id)
    }
    fn embedder(&self, id: &str) -> Result<Box<dyn SpeakerEmbeddingProvider>> {
        self.embedder(id)
    }
    fn vad(&self) -> Result<Box<dyn VoiceActivityProvider>> {
        self.vad()
    }
    fn text(&self, id: &str, gpu: bool) -> Result<Box<dyn TextProvider>> {
        self.text(id, gpu)
    }
    fn online(&self, model: &OnlineModel) -> Result<Box<dyn TextProvider>> {
        md_online::provider(model)
    }
    fn voice(
        &self,
        service: VoiceService,
        key: Option<zeroize::Zeroizing<String>>,
    ) -> Result<Box<dyn SpeechToTextProvider>> {
        md_online::voice::provider(service, key)
    }
    fn keep_voice_ready(&self, wanted: bool) {
        md_online::voice::keep_ready(wanted);
    }
    fn meaning(&self, id: &str, gpu: bool) -> Result<Box<dyn MeaningProvider>> {
        self.meaning(id, gpu)
    }
    fn knows_voices(&self, id: &str) -> bool {
        self.knows_voices(id)
    }
    fn voice_scale(&self, id: &str) -> VoiceScale {
        self.voice_scale(id)
    }
    fn installed_speech(&self) -> Vec<ModelDescriptor> {
        self.models(&Settings::default())
            .into_iter()
            .filter(|m| m.status == ModelStatus::Installed)
            .map(|m| m.descriptor)
            .filter(|d| d.purpose == ModelPurpose::SpeechToText)
            .collect()
    }
}

pub fn total_memory() -> u64 {
    system_value(c"hw.memsize").unwrap_or(0)
}

/// 1 is normal. At 2 macOS asks for memory back, at 4 it is in distress.
pub(crate) fn memory_pressure() -> u32 {
    system_value(c"kern.memorystatus_vm_pressure_level").unwrap_or(1)
}

/// `T` must be an integer of the size the system uses for this name.
fn system_value<T: Default>(name: &std::ffi::CStr) -> Option<T> {
    let mut value = T::default();
    let mut size = std::mem::size_of::<T>();
    // SAFETY: the name is NUL-terminated and `value` is as large as `size`.
    let status = unsafe {
        libc::sysctlbyname(
            name.as_ptr(),
            (&raw mut value).cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    (status == 0).then_some(value)
}
