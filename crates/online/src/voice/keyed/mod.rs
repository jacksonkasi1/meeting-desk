//! Voice services a person uses with a key of their own. One HTTPS request for
//! each phrase; the sound is only ever in memory.

mod deepgram;
mod http;
mod openai;
mod sound;
#[cfg(test)]
mod tests;

use http::Http;
use md_types::*;
use zeroize::Zeroizing;

/// A key is much shorter. Anything longer was pasted by mistake.
const LONGEST_KEY: usize = 512;

pub(super) fn provider(
    service: VoiceService,
    key: Zeroizing<String>,
) -> Result<Box<dyn SpeechToTextProvider>> {
    Ok(Box::new(Keyed::new(service, key, home(service)?)?))
}

pub(super) fn no_key(service: VoiceService) -> AppError {
    let message = format!("There is no key for {}.", service.name());
    AppError::new(ErrorCode::InvalidState, message)
        .with_action("Add your key in AI Models, under Speech, or choose On this Mac.")
}

/// Asks the service whether it knows this key. Sends no sound and costs nothing.
pub fn check_key(service: VoiceService, key: &str) -> Result<()> {
    check_key_at(home(service)?, service, key)
}

fn check_key_at(home: &str, service: VoiceService, key: &str) -> Result<()> {
    let http = Http::new(home, service, key)?;
    match service {
        VoiceService::Deepgram => deepgram::check_key(&http),
        VoiceService::OpenAi => openai::check_key(&http),
        VoiceService::Codex => Err(needs_none()),
    }
}

fn home(service: VoiceService) -> Result<&'static str> {
    match service {
        VoiceService::Deepgram => Ok("https://api.deepgram.com"),
        VoiceService::OpenAi => Ok("https://api.openai.com"),
        VoiceService::Codex => Err(needs_none()),
    }
}

fn needs_none() -> AppError {
    AppError::internal("Codex needs no key.")
}

struct Keyed {
    service: VoiceService,
    descriptor: ModelDescriptor,
    http: Http,
    openai: openai::Memory,
}

impl Keyed {
    fn new(service: VoiceService, key: Zeroizing<String>, home: &str) -> Result<Self> {
        Ok(Self {
            service,
            descriptor: descriptor(service),
            http: Http::new(home, service, &key)?,
            openai: openai::Memory::default(),
        })
    }
}

fn descriptor(service: VoiceService) -> ModelDescriptor {
    ModelDescriptor {
        id: service.model_id().into(),
        name: service.name().into(),
        version: String::new(),
        purpose: ModelPurpose::SpeechToText,
        runtime: "online".into(),
        languages: vec!["multilingual".into()],
        platforms: vec![],
        // It takes none of this Mac.
        memory_bytes: 0,
        gpu: false,
        word_timestamps: service == VoiceService::Deepgram,
        license: String::new(),
        files: vec![],
        bundled: false,
        recommended: false,
        maker: service.name().into(),
        summary: String::new(),
        speed: None,
        accuracy: Default::default(),
        live: true,
        phrase_by_phrase: false,
    }
}

impl ModelProvider for Keyed {
    fn descriptor(&self) -> &ModelDescriptor {
        &self.descriptor
    }

    /// Nothing to prepare: the first request opens the connection.
    fn load(&mut self) -> Result<()> {
        Ok(())
    }

    fn unload(&mut self) {}

    fn health(&self) -> Health {
        Health::Loaded
    }
}

impl SpeechToTextProvider for Keyed {
    fn transcribe(
        &mut self,
        pcm: &[i16],
        options: &TranscribeOptions,
        cancel: &CancelToken,
    ) -> Result<Vec<SpeechSegment>> {
        cancel.check()?;
        // The engine warms models up with silence, and every request is paid.
        if sound::is_silent(pcm) {
            return Ok(vec![]);
        }
        let wav = sound::wav(pcm);
        let length_ms = sound::length_ms(pcm);
        let found = match self.service {
            VoiceService::Deepgram => {
                deepgram::transcribe(&self.http, &wav, length_ms, options, cancel)
            }
            _ => openai::transcribe(
                &self.http,
                &mut self.openai,
                &wav,
                length_ms,
                options,
                cancel,
            ),
        }?;
        Ok(found.into_iter().collect())
    }

    fn may_repeat(&self) -> bool {
        false
    }
}
