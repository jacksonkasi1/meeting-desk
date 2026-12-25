//! The preview's own thread: loads the models, follows the recording and
//! gives up when this Mac cannot keep up.

use super::language::{quickest, Languages};
use super::listener::{Listener, Models, LINE_MS};
use super::page::Page;
use super::speakers::Speakers;
use super::tee::Heard;
use super::{lock, Choice, Room};
use crate::dictionary::Dictionary;
use crate::voice::{self, Speech};
use crate::{languages, Providers};
use md_types::*;
use std::sync::mpsc::Receiver;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const LISTEN_EVERY: Duration = Duration::from_millis(100);
const BEHIND_MS: i64 = 15_000;
const TOO_SLOW_MS: i64 = 90_000;

/// Everything the preview's own thread works with.
pub struct Listening<'a> {
    pub providers: &'a dyn Providers,
    pub settings: &'a Settings,
    pub language: &'a Mutex<Option<String>>,
    pub heard: &'a Receiver<Heard>,
    pub page: &'a Page,
    pub room: &'a dyn Room,
    pub cancel: &'a CancelToken,
}

/// Why listening ended without a failure.
struct LanguageChanged;

impl Listening<'_> {
    pub fn run(&self) {
        std::thread::scope(|scope| {
            let speakers = Speakers::start(
                scope,
                self.providers,
                &self.settings.speaker_model,
                self.page,
                self.cancel,
            );
            // Dropped before the scope ends, which ends that thread too.
            self.listen_on(Listener::new(speakers));
        });
    }

    fn listen_on(&self, mut listener: Listener) {
        // Once a service is switched off, this Mac goes on by itself.
        let mut service = voice::chosen(self.settings, Speech::Live);
        loop {
            let language = lock(self.language).clone();
            match self.listen(language.clone(), &service, &mut listener) {
                Ok(LanguageChanged) => {}
                Err(_) if self.cancel.is_cancelled() => return,
                Err(_) if self.was_switched_off(&service) => service = Ok(None),
                Err(e) => {
                    log::warn!("live transcript stopped: {:?}", e.code);
                    let another_language_may_work = e.code == ErrorCode::InvalidInput;
                    self.page.state(LiveState::Off, Some(e.message));
                    if !another_language_may_work || !self.wait_for_other(&language) {
                        return;
                    }
                }
            }
        }
    }

    fn was_switched_off(&self, service: &Result<Option<Choice>>) -> bool {
        matches!(service, Ok(Some((id, _))) if !self.providers.may_hear(id))
    }

    /// False when the recording ended first.
    fn wait_for_other(&self, language: &Option<String>) -> bool {
        while !self.cancel.is_cancelled() {
            if *lock(self.language) != *language {
                return true;
            }
            // Audio is dropped here, so that it does not pile up.
            let _ = self.heard.recv_timeout(LISTEN_EVERY);
        }
        false
    }

    fn listen(
        &self,
        language: Option<String>,
        service: &Result<Option<Choice>>,
        listener: &mut Listener,
    ) -> Result<LanguageChanged> {
        let Self {
            providers,
            settings,
            heard,
            page,
            room,
            cancel,
            ..
        } = *self;
        page.state(LiveState::Starting, None);
        let installed = providers.installed_speech();
        let spoken = language
            .as_ref()
            .map_or(settings.candidate_languages.clone(), |l| vec![l.clone()]);
        let choice = service.clone()?.unwrap_or_else(|| {
            let model = quickest(&settings.speech_model, &installed, &spoken);
            (model, settings.hardware_acceleration)
        });
        if let Some(m) = installed.iter().find(|m| m.id == choice.0) {
            languages::check(m, language.as_deref())?;
        }
        room.clear(&choice, cancel);
        cancel.check()?;
        let mut vad = providers.vad()?;
        let mut speech = providers.speech(&choice.0, choice.1)?;
        listener.language = Languages::new(language.clone(), settings.candidate_languages.clone());
        listener.language.hints = Dictionary::new(&settings.dictionary).hints();
        let mut models = Models {
            vad: vad.as_mut(),
            speech: speech.as_mut(),
            room,
        };
        // Before saying that words will appear.
        models.warm_up(&listener.language.options(), cancel)?;
        page.state(LiveState::On, None);
        let result = loop {
            if let Err(e) = cancel.check() {
                break Err(e);
            }
            if *lock(self.language) != language {
                // Finish the sentence in the language it was spoken in.
                listener.settle = true;
                break listener
                    .step(&mut models, page, cancel)
                    .map(|()| LanguageChanged);
            }
            if let Err(e) = self.hear(heard, listener, &mut models) {
                break Err(e);
            }
            // Paused, or no microphone is delivering.
            listener.settle = listener.last_heard.elapsed() > Duration::from_secs(1);
            if let Err(e) = listener.step(&mut models, page, cancel) {
                break Err(e);
            }
            let backlog = listener.mix.ready_ms();
            if backlog > TOO_SLOW_MS {
                break Err(AppError::new(
                    ErrorCode::InvalidState,
                    "Live words stopped because this Mac cannot keep up with the chosen speech model. The recording is not affected.",
                ));
            }
            let state = if backlog > BEHIND_MS + LINE_MS {
                LiveState::Behind
            } else {
                LiveState::On
            };
            page.state(state, None);
        };
        speech.unload();
        vad.unload();
        result
    }

    /// Collects what arrives within one round.
    fn hear(
        &self,
        heard: &Receiver<Heard>,
        listener: &mut Listener,
        models: &mut Models,
    ) -> Result<()> {
        let deadline = Instant::now() + LISTEN_EVERY;
        while let Ok(h) = heard.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            if h.group < listener.group {
                // A microphone the user has just switched away from.
                continue;
            }
            listener.follow(&h, models, self.page, self.cancel)?;
        }
        Ok(())
    }
}
