//! The models this executable can run itself, and where the others run.

mod diarize;
mod turns;
mod vad;
mod whisper;
mod words;

use md_types::{AppError, ErrorCode, ModelPurpose, Result};
use md_worker_core::protocol::LoadSpec;
use md_worker_core::{audio, cancelled, fluid, gguf, Engine, Hooks, Load};
use serde_json::Value;

/// An adapter for one kind of model. Adding a runtime means adding a row.
pub struct Runtime {
    pub key: &'static str,
    pub purpose: ModelPurpose,
    /// Checks a catalogue entry's options without loading anything.
    pub check: fn(&Value, &[String]) -> Result<()>,
    pub place: Place,
}

pub enum Place {
    /// In this executable, started again as a worker.
    Here(Load),
    /// In another executable beside it, because its native libraries cannot be
    /// linked together with ours.
    Beside(&'static str),
}

pub const FLUID_WORKER: &str = "md-worker-fluid";
pub const LANGUAGE_RUNTIME: &str = "llama.cpp";

pub const RUNTIMES: &[Runtime] = &[
    Runtime {
        key: "whisper.cpp",
        purpose: ModelPurpose::SpeechToText,
        check: whisper::check,
        place: Place::Here(whisper::load),
    },
    Runtime {
        key: "whisper.cpp",
        purpose: ModelPurpose::VoiceActivity,
        check: vad::check,
        place: Place::Here(vad::load),
    },
    Runtime {
        key: "sherpa-onnx",
        purpose: ModelPurpose::SpeakerDiarization,
        check: diarize::check,
        place: Place::Here(diarize::load),
    },
    Runtime {
        key: "transcribe.cpp",
        purpose: ModelPurpose::SpeechToText,
        check: |value, files| gguf::options(value, files).map(|_| ()),
        place: Place::Beside("md-worker-gguf"),
    },
    Runtime {
        key: LANGUAGE_RUNTIME,
        purpose: ModelPurpose::Summary,
        check: gguf::check_language_model,
        place: Place::Beside("md-worker-llama"),
    },
    Runtime {
        key: LANGUAGE_RUNTIME,
        purpose: ModelPurpose::Search,
        check: gguf::check_language_model,
        place: Place::Beside("md-worker-llama"),
    },
    Runtime {
        key: "fluidaudio",
        purpose: ModelPurpose::SpeechToText,
        check: |value, _| fluid::check(value, ModelPurpose::SpeechToText),
        place: Place::Beside(FLUID_WORKER),
    },
    Runtime {
        key: "fluidaudio",
        purpose: ModelPurpose::SpeakerDiarization,
        check: |value, _| fluid::check(value, ModelPurpose::SpeakerDiarization),
        place: Place::Beside(FLUID_WORKER),
    },
];

/// How alike the voice prints of a speaker model come out.
pub fn voice_scale(options: &Value) -> md_types::VoiceScale {
    diarize::scale(options)
}

pub fn runtime(key: &str, purpose: ModelPurpose) -> Result<&'static Runtime> {
    RUNTIMES
        .iter()
        .find(|r| r.key == key && r.purpose == purpose)
        .ok_or_else(unsupported)
}

fn unsupported() -> AppError {
    AppError::new(
        ErrorCode::ModelIncompatible,
        "This version cannot run that kind of model",
    )
}

fn load(spec: &LoadSpec) -> Result<Box<dyn Engine>> {
    match runtime(&spec.runtime, spec.purpose)?.place {
        Place::Here(load) => load(spec),
        Place::Beside(_) => Err(unsupported()),
    }
}

/// Runs the worker until its input closes. Call it first in `main` when the
/// process was started with `--inference-worker`.
pub fn worker_main() -> ! {
    md_worker_core::serve(Hooks {
        quiet: whisper_rs::install_logging_hooks,
        warm_gpu: whisper::warm_gpu,
        core_ml: false,
        load,
    })
}
