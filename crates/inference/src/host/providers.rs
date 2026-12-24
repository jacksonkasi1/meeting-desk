//! The provider interfaces, implemented on top of a shared worker.

use super::process::{crashed, Partial};
use super::shared::Shared;
use crate::protocol::{Response, Task, Writing, MAX_TEXT};
use md_types::*;
use std::sync::Arc;
use zeroize::Zeroizing;

pub struct Provider {
    descriptor: ModelDescriptor,
    worker: Arc<Shared>,
    /// Whether this provider counts as a user of the worker.
    holding: bool,
}

impl Provider {
    pub fn new(descriptor: ModelDescriptor, worker: Arc<Shared>) -> Self {
        Self {
            descriptor,
            worker,
            holding: false,
        }
    }

    fn hold(&mut self) {
        if !self.holding {
            self.holding = true;
            self.worker.retain();
        }
    }

    fn run(&mut self, task: Task, pcm: &[i16], cancel: &CancelToken) -> Result<Response> {
        self.hold();
        self.worker.run(task, pcm, cancel)
    }
}

impl ModelProvider for Provider {
    fn descriptor(&self) -> &ModelDescriptor {
        &self.descriptor
    }

    fn load(&mut self) -> Result<()> {
        self.hold();
        self.worker.load(&CancelToken::default())
    }

    fn unload(&mut self) {
        if std::mem::take(&mut self.holding) {
            self.worker.release();
        }
    }

    fn health(&self) -> Health {
        self.worker.health()
    }
}

impl Drop for Provider {
    fn drop(&mut self) {
        self.unload();
    }
}

impl SpeechToTextProvider for Provider {
    fn transcribe(
        &mut self,
        pcm: &[i16],
        options: &TranscribeOptions,
        cancel: &CancelToken,
    ) -> Result<Vec<SpeechSegment>> {
        match self.run(Task::Transcribe(options.clone()), pcm, cancel)? {
            Response::Segments(segments) => Ok(segments),
            _ => Err(crashed()),
        }
    }

    fn listen(
        &mut self,
        pcm: &[i16],
        options: &TranscribeOptions,
        new_line: bool,
        cancel: &CancelToken,
    ) -> Result<Option<String>> {
        let options = options.clone();
        match self.run(Task::Listen { options, new_line }, pcm, cancel)? {
            Response::Line(text) => Ok(text),
            _ => Err(crashed()),
        }
    }

    fn detect_language(
        &mut self,
        pcm: &[i16],
        candidates: &[String],
        cancel: &CancelToken,
    ) -> Result<Option<(String, f32)>> {
        match self.run(Task::DetectLanguage(candidates.to_vec()), pcm, cancel)? {
            Response::Language(found) => Ok(found),
            _ => Err(crashed()),
        }
    }
}

impl VoiceActivityProvider for Provider {
    fn detect(&mut self, pcm: &[i16], cancel: &CancelToken) -> Result<Vec<Span>> {
        match self.run(Task::DetectSpeech, pcm, cancel)? {
            Response::Spans(spans) => Ok(spans),
            _ => Err(crashed()),
        }
    }
}

impl SpeakerDiarizationProvider for Provider {
    fn diarize(
        &mut self,
        pcm: &[i16],
        expected_speakers: Option<u32>,
        cancel: &CancelToken,
    ) -> Result<Vec<SpeakerTurn>> {
        match self.run(Task::Diarize { expected_speakers }, pcm, cancel)? {
            Response::Turns(turns) => Ok(turns),
            _ => Err(crashed()),
        }
    }
}

impl SpeakerEmbeddingProvider for Provider {
    fn embed(&mut self, pcm: &[i16], cancel: &CancelToken) -> Result<Option<Vec<f32>>> {
        match self.run(Task::Embed, pcm, cancel)? {
            Response::Embedding(values) => Ok(values),
            _ => Err(crashed()),
        }
    }
}

impl TextProvider for Provider {
    /// Known once the model has been loaded, and 0 before.
    fn context_tokens(&self) -> u32 {
        self.worker.context_tokens()
    }

    fn count_tokens(&mut self, text: &str, cancel: &CancelToken) -> Result<u32> {
        if text.len() > MAX_TEXT {
            return Err(too_long());
        }
        let task = Task::CountTokens(Zeroizing::new(text.to_owned()));
        match self.run(task, &[], cancel)? {
            Response::Tokens(count) => Ok(count),
            _ => Err(crashed()),
        }
    }

    fn generate(&mut self, prompt: &Prompt, cancel: &CancelToken) -> Result<String> {
        self.write(prompt, None, cancel)
    }

    fn generate_live(
        &mut self,
        prompt: &Prompt,
        so_far: &mut dyn FnMut(&str),
        cancel: &CancelToken,
    ) -> Result<String> {
        self.write(prompt, Some(so_far), cancel)
    }
}

impl Provider {
    fn write(
        &mut self,
        prompt: &Prompt,
        so_far: Option<&mut Partial<'_>>,
        cancel: &CancelToken,
    ) -> Result<String> {
        let grammar = prompt.grammar.as_ref().map_or(0, String::len);
        if prompt.instructions.len() + prompt.material.len() + grammar > MAX_TEXT {
            return Err(too_long());
        }
        self.hold();
        let task = Task::Write(Writing::new(prompt, so_far.is_some()));
        match self.worker.run_live(task, &[], cancel, so_far)? {
            Response::Text(mut text) => Ok(std::mem::take(&mut *text)),
            _ => Err(crashed()),
        }
    }
}

fn too_long() -> AppError {
    AppError::new(
        ErrorCode::InvalidInput,
        "The text is too long for this model",
    )
    .with_action("Give it less text at once")
}
