//! Who turns speech into words: a model on this Mac, or the online service
//! that a person chose. The engine names both the same way, so meetings and
//! dictation treat them alike. Voice activity and speakers always stay on
//! this Mac.

use crate::live::Choice;
use crate::Providers;
use md_store::Store;
use md_types::*;
use std::sync::Arc;

/// What the words are for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Speech {
    /// Dictation, and the words shown during a recording.
    Live,
    /// The transcript of a whole recording, or of a file that was added.
    Finished { added: bool },
}

/// The chosen service, if it does this. None is the model on this Mac. Fails
/// where it was chosen but may not be used: another never steps in.
pub(crate) fn chosen(settings: &Settings, what: Speech) -> Result<Option<Choice>> {
    let service = settings.online.voice.filter(|service| {
        let connected = &settings.online.connected;
        (what != Speech::Finished { added: true } || service.takes_files())
            && (service.needs_key() || connected.contains(&OnlineApp::Codex))
    });
    if service.is_some() && settings.block_network {
        return Err(AppError::new(
            ErrorCode::Network,
            "Internet access is blocked, so the online voice service cannot listen.",
        )
        .with_action(
            "Choose the speech model on this Mac, or allow internet access in Settings.",
        ));
    }
    Ok(service.map(|service| (service.model_id().to_owned(), false)))
}

/// Whether the words shown during a recording become its transcript: the
/// service hears only as fast as people speak, so it is not asked twice.
pub(crate) fn keeps_live_words(settings: &Settings) -> bool {
    let codex = VoiceService::Codex.model_id();
    matches!(chosen(settings, Speech::Live), Ok(Some((id, _))) if id == codex)
}

pub(crate) fn is_online(model: &str) -> bool {
    VoiceService::of_model(model).is_some()
}

fn still_chosen(store: &Store, service: VoiceService) -> Result<()> {
    let now = chosen(&store.settings()?, Speech::Live)?;
    if now.is_some_and(|(id, _)| id == service.model_id()) {
        return Ok(());
    }
    Err(AppError::new(
        ErrorCode::ModelMissing,
        format!("{} is no longer chosen for voice to text.", service.name()),
    )
    .with_action("Try again with the model that is chosen now."))
}

/// Asks before each piece of sound whether the person still wants it sent. A
/// recording goes on for hours, and switching a service off counts at once.
struct Guarded {
    inner: Box<dyn SpeechToTextProvider>,
    store: Store,
    service: VoiceService,
}

impl Guarded {
    fn check(&mut self) -> Result<()> {
        // Unloading ends the connection, with what still waits in it.
        still_chosen(&self.store, self.service).inspect_err(|_| self.inner.unload())
    }
}

impl ModelProvider for Guarded {
    fn descriptor(&self) -> &ModelDescriptor {
        self.inner.descriptor()
    }
    fn load(&mut self) -> Result<()> {
        self.check()?;
        self.inner.load()
    }
    fn unload(&mut self) {
        self.inner.unload();
    }
    fn health(&self) -> Health {
        self.inner.health()
    }
}

impl SpeechToTextProvider for Guarded {
    fn transcribe(
        &mut self,
        pcm: &[i16],
        options: &TranscribeOptions,
        cancel: &CancelToken,
    ) -> Result<Vec<SpeechSegment>> {
        self.check()?;
        self.inner.transcribe(pcm, options, cancel)
    }
    fn listen(
        &mut self,
        pcm: &[i16],
        options: &TranscribeOptions,
        new_line: bool,
        cancel: &CancelToken,
    ) -> Result<Option<String>> {
        self.check()?;
        self.inner.listen(pcm, options, new_line, cancel)
    }
    fn rest_of_line(&mut self) -> Option<String> {
        self.inner.rest_of_line()
    }
    fn finish_words(&mut self, cancel: &CancelToken) -> Result<()> {
        self.inner.finish_words(cancel)
    }
    fn forget_words(&mut self) {
        self.inner.forget_words();
    }
    fn may_repeat(&self) -> bool {
        self.inner.may_repeat()
    }
    fn detect_language(
        &mut self,
        pcm: &[i16],
        candidates: &[String],
        cancel: &CancelToken,
    ) -> Result<Option<(String, f32)>> {
        self.check()?;
        self.inner.detect_language(pcm, candidates, cancel)
    }
}

/// The models of `inner`, and the online services with the keys in `store`.
pub(crate) struct WithServices {
    pub inner: Arc<dyn Providers>,
    pub store: Store,
}

impl Providers for WithServices {
    fn speech(&self, id: &str, gpu: bool) -> Result<Box<dyn SpeechToTextProvider>> {
        let Some(service) = VoiceService::of_model(id) else {
            return self.inner.speech(id, gpu);
        };
        // The settings may have changed since it was chosen.
        still_chosen(&self.store, service)?;
        let key = match service.needs_key() {
            true => self.store.voice_key(service)?,
            false => None,
        };
        Ok(Box::new(Guarded {
            inner: self.inner.voice(service, key)?,
            store: self.store.clone(),
            service,
        }))
    }
    fn keep_voice_ready(&self, wanted: bool) {
        self.inner.keep_voice_ready(wanted);
    }
    fn may_hear(&self, id: &str) -> bool {
        VoiceService::of_model(id).is_none_or(|s| still_chosen(&self.store, s).is_ok())
    }
    fn diarizer(&self, id: &str) -> Result<Box<dyn SpeakerDiarizationProvider>> {
        self.inner.diarizer(id)
    }
    fn embedder(&self, id: &str) -> Result<Box<dyn SpeakerEmbeddingProvider>> {
        self.inner.embedder(id)
    }
    fn vad(&self) -> Result<Box<dyn VoiceActivityProvider>> {
        self.inner.vad()
    }
    fn text(&self, id: &str, gpu: bool) -> Result<Box<dyn TextProvider>> {
        self.inner.text(id, gpu)
    }
    fn online(&self, model: &OnlineModel) -> Result<Box<dyn TextProvider>> {
        self.inner.online(model)
    }
    fn meaning(&self, id: &str, gpu: bool) -> Result<Box<dyn MeaningProvider>> {
        self.inner.meaning(id, gpu)
    }
    fn knows_voices(&self, id: &str) -> bool {
        self.inner.knows_voices(id)
    }
    fn voice_scale(&self, id: &str) -> VoiceScale {
        self.inner.voice_scale(id)
    }
    fn installed_speech(&self) -> Vec<ModelDescriptor> {
        self.inner.installed_speech()
    }
    fn release_speech(&self, speech: &mut dyn SpeechToTextProvider, settings: &Settings) {
        self.inner.release_speech(speech, settings);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_goes_only_where_the_person_sent_it() {
        let mut settings = Settings::default();
        let name = |s: &Settings, what| chosen(s, what).unwrap().map(|c| c.0);
        assert_eq!(name(&settings, Speech::Live), None, "off at first");

        settings.online.voice = Some(VoiceService::Codex);
        assert_eq!(name(&settings, Speech::Live), None, "not connected");
        settings.online.connected = vec![OnlineApp::Codex];
        assert_eq!(name(&settings, Speech::Live).unwrap(), "online:codex");
        let recorded = Speech::Finished { added: false };
        let added = Speech::Finished { added: true };
        assert_eq!(name(&settings, recorded).unwrap(), "online:codex");
        assert_eq!(name(&settings, added), None);

        settings.online.voice = Some(VoiceService::Deepgram);
        assert_eq!(name(&settings, Speech::Live).unwrap(), "online:deepgram");
        assert_eq!(name(&settings, added).unwrap(), "online:deepgram");

        settings.block_network = true;
        assert!(chosen(&settings, Speech::Live).is_err());
        settings.online.voice = Some(VoiceService::Codex);
        assert!(chosen(&settings, added).unwrap().is_none());
    }
}
