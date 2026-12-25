//! Which model writes a dictation, and keeping it for the next one.

use crate::languages;
use crate::live::language::quickest;
use crate::live::listener::Models;
use crate::live::{Choice, Room};
use crate::queue::Queue;
use crate::voice::{self, Speech};
use crate::writer::fit_together;
use crate::Providers;
use md_types::*;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

pub struct Loaded {
    pub model: Choice,
    /// It has answered once.
    pub ready: bool,
    vad: Box<dyn VoiceActivityProvider>,
    speech: Box<dyn SpeechToTextProvider>,
}

impl Loaded {
    /// Loads nothing yet. Fails if the model is not installed.
    pub fn new(providers: &dyn Providers, model: Choice) -> Result<Self> {
        let speech = providers.speech(&model.0, model.1).map_err(no_model)?;
        Ok(Self {
            vad: providers.vad()?,
            speech,
            model,
            ready: false,
        })
    }

    pub fn present<'a>(&'a mut self, room: &'a dyn Room) -> Models<'a> {
        Models {
            vad: self.vad.as_mut(),
            speech: self.speech.as_mut(),
            room,
        }
    }

    /// What still came of the dictation before does not open the next.
    pub fn forget_words(&mut self) {
        self.speech.forget_words();
    }

    /// A call may have ended while it was kept.
    pub fn is_ready(&self) -> bool {
        let is_there = || self.speech.health() == Health::Loaded;
        self.ready && (!voice::is_online(&self.model.0) || is_there())
    }

    /// Loads both models, unless they were kept.
    pub fn warm_up(
        &mut self,
        room: &dyn Room,
        options: &TranscribeOptions,
        cancel: &CancelToken,
    ) -> Result<()> {
        if !self.is_ready() {
            self.present(room).warm_up(options, cancel)?;
            self.ready = true;
        }
        Ok(())
    }
}

impl Drop for Loaded {
    fn drop(&mut self) {
        self.speech.unload();
        self.vad.unload();
    }
}

fn no_model(e: AppError) -> AppError {
    if e.code != ErrorCode::ModelMissing {
        return e;
    }
    AppError::new(e.code, "Add a speech model to dictate.").with_action("Choose one in AI Models.")
}

/// The model the live words of a meeting would use, or the one they are using
/// now if it knows the languages: then nothing has to be loaded.
pub fn choose(providers: &dyn Providers, queue: &Queue, settings: &Settings) -> Result<Choice> {
    if let Some(service) = voice::chosen(settings, Speech::Live)? {
        return Ok(service);
    }
    let installed = providers.installed_speech();
    let spoken = match &settings.default_language {
        Some(language) => vec![language.clone()],
        None => settings.candidate_languages.clone(),
    };
    let own = quickest(&settings.speech_model, &installed, &spoken);
    let find = |id: &str| installed.iter().find(|m| m.id == id);
    let knows = |m: &ModelDescriptor| {
        let all = m.languages.is_empty() || m.languages.iter().any(|l| l == "multilingual");
        let each = |l: &String| languages::check(m, Some(l)).is_ok();
        all || !spoken.is_empty() && spoken.iter().all(each)
    };
    let own_choice = (own.clone(), settings.hardware_acceleration);
    let theirs = queue.meeting_model().filter(|m| *m != own_choice);
    // A service listens to a meeting only as long as it is chosen.
    if let Some(theirs) = theirs.filter(|m| !voice::is_online(&m.0)) {
        if find(&theirs.0).is_none_or(knows) {
            return Ok(theirs);
        }
        let needed = |id: &str| find(id).map_or(0, |m| m.memory_bytes);
        if !fit_together(crate::total_memory(), needed(&theirs.0), needed(&own)) {
            return Err(AppError::new(
                ErrorCode::InsufficientMemory,
                "The speech model of this recording does not understand the language you dictate in, and there is too little memory for another one.",
            )
            .with_action("Dictate after the recording, or choose a model in AI Models that knows both languages."));
        }
    }
    if let (Some(m), Some(language)) = (find(&own), &settings.default_language) {
        if languages::check(m, Some(language)).is_err() {
            return Err(AppError::new(
                ErrorCode::InvalidInput,
                format!("{} does not understand your language.", m.name),
            )
            .with_action("Choose another speech model in AI Models, then try again."));
        }
    }
    Ok(own_choice)
}

/// The models of the last dictation, so that the next one starts quickly.
pub struct Kept {
    queue: Queue,
    /// With a number of its own, to know it again.
    slot: Mutex<Slot>,
}

#[derive(Default)]
struct Slot {
    last: u64,
    models: Option<Loaded>,
}

impl Kept {
    pub fn new(queue: Queue) -> Self {
        Self {
            queue,
            slot: Mutex::default(),
        }
    }

    fn slot(&self) -> MutexGuard<'_, Slot> {
        self.slot.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Empty afterwards: a different model leaves the memory.
    pub fn take(&self, model: &Choice) -> Option<Loaded> {
        let mut slot = self.slot();
        let models = slot.models.take();
        let same = models.filter(|m| m.model == *model);
        self.queue.keep(None);
        same
    }

    pub fn put(&self, models: Loaded) -> u64 {
        let mut slot = self.slot();
        // A service takes no memory, so nobody has to wait until it leaves.
        let takes_memory = !voice::is_online(&models.model.0);
        self.queue.keep(takes_memory.then(|| models.model.clone()));
        slot.last += 1;
        slot.models = Some(models);
        slot.last
    }

    /// Returns once these models have been unloaded, or taken by the next
    /// dictation: after they were idle for this many seconds, or when somebody
    /// else needs the memory.
    pub fn watch(&self, number: u64, seconds: impl Fn() -> u32) {
        let since = Instant::now();
        loop {
            let idle = since.elapsed() >= Duration::from_secs(seconds().into());
            let mut slot = self.slot();
            if slot.last != number || slot.models.is_none() {
                return;
            }
            let is_online = slot
                .models
                .as_ref()
                .is_some_and(|m| voice::is_online(&m.model.0));
            let must_leave = match is_online {
                true => self.queue.is_stopping(),
                false => self.queue.kept_must_leave(),
            };
            if idle || must_leave {
                // Told only once the memory is free.
                slot.models = None;
                self.queue.keep(None);
                return;
            }
            drop(slot);
            self.queue.pause();
        }
    }
}
