//! Corrects dictated words, or puts them into a style, while a person waits to
//! see them. That goes before everything else and has a time limit: afterwards
//! the words are written as they were spoken.

use super::*;
use crate::assistant::{self, Mind};
use std::sync::mpsc::{channel, Sender};
use zeroize::Zeroizing;

/// How long a person waits at most, by the length of what they said.
const FIRST: Duration = Duration::from_secs(6);
const LETTERS_A_SECOND: usize = 60;
const LONGEST: Duration = Duration::from_secs(20);

#[derive(Default)]
pub(super) struct Tidying {
    /// Somebody dictates, so the model is loaded meanwhile.
    prepare: bool,
    now: Option<Wanted>,
    /// Counts what was given up, also before it got here.
    given_up: u64,
}

struct Wanted {
    text: Zeroizing<String>,
    wish: WritingSettings,
    cancel: Option<CancelToken>,
    /// Dropped without an answer when it is given up.
    to: Sender<Option<Zeroizing<String>>>,
}

fn patience(text: &str) -> Duration {
    let more = Duration::from_secs((text.chars().count() / LETTERS_A_SECOND) as u64);
    (FIRST + more).min(LONGEST)
}

impl Writer {
    /// The speech model is there, so the text model can come too.
    pub fn prepare_tidying(&self) {
        let inner = &self.0;
        let fits = |s: &Settings| s.writing.is_on() && inner.fits_beside_speech(s) == Ok(true);
        if !inner.queue.is_recording() && inner.store.settings().is_ok_and(|s| fits(&s)) {
            lock(&inner.tidying).prepare = true;
            inner.queue.wake();
        }
    }

    /// To be passed to [`Self::tidy`], which then knows of a cancellation in
    /// between.
    pub fn tidying_mark(&self) -> u64 {
        lock(&self.0.tidying).given_up
    }

    /// Blocks. None when the words should stay as they are, for any reason.
    pub fn tidy(&self, text: &str, mark: u64) -> Option<Zeroizing<String>> {
        let inner = &self.0;
        let settings = inner.store.settings().ok()?;
        if !settings.writing.is_on() || text.trim().is_empty() {
            return None;
        }
        text_model(&*inner.providers, &settings).ok()?;
        if inner.queue.is_recording() {
            inner.has_room_beside().ok()?;
        }
        let (to, from) = channel();
        {
            let mut tidying = lock(&inner.tidying);
            if tidying.given_up != mark {
                return None;
            }
            tidying.now = Some(Wanted {
                text: Zeroizing::new(text.to_owned()),
                wish: settings.writing,
                cancel: None,
                to,
            });
        }
        // Whatever is being written starts again afterwards.
        if let Some(summary) = lock(&inner.writing).as_ref() {
            summary.cancel.cancel();
        }
        self.read_again();
        inner.queue.wake();
        let answer = from.recv_timeout(patience(text));
        if answer.is_err() {
            inner.forget_tidying();
        }
        answer.ok().flatten()
    }

    pub fn cancel_tidying(&self) {
        lock(&self.0.tidying).given_up += 1;
        self.0.forget_tidying();
    }
}

impl Inner {
    pub(super) fn forget_tidying(&self) {
        let mut tidying = lock(&self.tidying);
        tidying.prepare = false;
        if let Some(cancel) = tidying.now.take().and_then(|w| w.cancel) {
            cancel.cancel();
        }
    }

    /// Returns whether it was busy with this.
    pub(super) fn tidy_next(&self, desk: &mut Option<Desk>, recording: bool) -> bool {
        let wanted = {
            let mut tidying = lock(&self.tidying);
            // Over before the model could be loaded.
            tidying.prepare &= self.queue.is_dictating() && !recording;
            if tidying.now.is_none() && !tidying.prepare {
                return false;
            }
            tidying.now.is_some()
        };
        if desk.is_none() {
            *desk = self.tidy_desk(recording);
        }
        let Some(present) = desk else {
            self.queue.pause();
            return true;
        };
        let result = guarded(|| {
            if wanted {
                self.tidy_with(present)
            } else {
                lock(&self.tidying).prepare = false;
                let cancel = present.room.begin().ok_or_else(AppError::cancelled)?;
                let settings = self.store.settings()?;
                self.model(present, &settings, &cancel).map(|_| None)
            }
        });
        let answer = match result.map_err(AppError::from) {
            Ok(answer) => answer,
            // Given up, or a recording begins, after which it is tried again.
            Err(e) if e.code == ErrorCode::Cancelled => return true,
            Err(e) => {
                log::warn!("a dictation could not be tidied: {:?}", e.code);
                // Whatever is wrong with the model, the next one starts anew.
                *desk = None;
                None
            }
        };
        if wanted {
            if let Some(wanted) = lock(&self.tidying).now.take() {
                let _ = wanted.to.send(answer);
            }
        }
        true
    }

    fn tidy_desk(&self, recording: bool) -> Option<Desk> {
        if recording {
            return self.desk_beside();
        }
        let shared = self.fits_beside_speech(&self.store.settings().ok()?).ok()?;
        self.queue.tidy_room(shared).map(|room| Desk {
            model: None,
            room,
            beside: false,
            shared,
        })
    }

    fn tidy_with(&self, desk: &mut Desk) -> Result<Option<Zeroizing<String>>, Failure> {
        let cancel = desk.room.begin().ok_or_else(AppError::cancelled)?;
        let (text, wish) = match &mut lock(&self.tidying).now {
            Some(wanted) => {
                wanted.cancel = Some(cancel.clone());
                (wanted.text.clone(), wanted.wish.clone())
            }
            None => return Err(AppError::cancelled().into()),
        };
        let settings = self.store.settings()?;
        let mut mind = Mind {
            model: self.model(desk, &settings, &cancel)?,
            store: &self.store,
            live: None,
            cancel: &cancel,
            tell: &mut |_| {},
        };
        let new = assistant::spoken::tidy(&mut mind, &text, &wish)?;
        Ok(new.map(Zeroizing::new))
    }
}
