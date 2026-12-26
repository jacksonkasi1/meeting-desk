//! Corrects dictated words, puts them into a style, or changes a selected text
//! by them, while a person waits to see it. That goes before everything else and has a time limit: afterwards
//! the words are written as they were spoken.

use super::*;
use crate::assistant::{self, Mind};
use std::sync::mpsc::{channel, Sender};
use zeroize::Zeroizing;

/// How long a person waits at most, by the length of what they said.
const FIRST: Duration = Duration::from_secs(3);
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
    work: Work,
    cancel: Option<CancelToken>,
    /// Dropped without an answer when it is given up.
    to: Sender<Option<Zeroizing<String>>>,
}

#[derive(Clone)]
pub(super) enum Work {
    Tidy(WritingSettings),
    /// The text was selected. This is what was said about it.
    Change(Zeroizing<String>),
    /// The text was selected, and its card asks for a new version.
    Revise(assistant::revise::Revision),
}

impl Work {
    /// Which model does it.
    fn what(&self) -> Use {
        match self {
            Work::Tidy(_) | Work::Change(_) => Use::Dictation,
            Work::Revise(_) => Use::Rewrite,
        }
    }

    fn patience(&self, text: &str) -> Duration {
        match self {
            // The card shows that it is being written and can be closed.
            Work::Revise(_) => super::revise::PATIENCE,
            _ => patience(text),
        }
    }
}

fn patience(text: &str) -> Duration {
    let more = Duration::from_secs((text.chars().count() / LETTERS_A_SECOND) as u64);
    (FIRST + more).min(LONGEST)
}

impl Writer {
    /// The speech model is there, so the text model can come too.
    pub fn prepare_tidying(&self) {
        let inner = &self.0;
        let fits = |s: &Settings| {
            s.writing.is_on() && inner.fits_beside_speech(s, Use::Dictation) == Ok(true)
        };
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
    pub fn tidy(&self, text: &str, wish: &WritingSettings, mark: u64) -> Option<Zeroizing<String>> {
        if !wish.is_on() || text.trim().is_empty() {
            return None;
        }
        self.can_change_text().ok()?;
        self.ask_model(text, Work::Tidy(wish.clone()), mark).ok()?
    }

    /// Blocks. Fails with a reason for the person: they see that nothing has
    /// changed.
    pub fn change(&self, text: &str, request: &str, mark: u64) -> Result<Zeroizing<String>> {
        self.can_change_text()?;
        let work = Work::Change(Zeroizing::new(request.to_owned()));
        self.ask_model(text, work, mark)?.ok_or_else(|| {
            AppError::new(
                ErrorCode::InvalidInput,
                "The text could not be changed like that.",
            )
            .with_action("Try it in other words. Your text is as it was.")
        })
    }

    /// Whether a text model could answer now.
    pub fn can_change_text(&self) -> Result<()> {
        let inner = &self.0;
        text_model(&*inner.providers, &inner.store.settings()?, Use::Dictation)?;
        if inner.queue.is_recording() {
            inner.has_room_beside(Use::Dictation)?;
        }
        Ok(())
    }

    pub(super) fn ask_model(
        &self,
        text: &str,
        work: Work,
        mark: u64,
    ) -> Result<Option<Zeroizing<String>>> {
        let inner = &self.0;
        let patience = work.patience(text);
        let (to, from) = channel();
        {
            let mut tidying = lock(&inner.tidying);
            if tidying.given_up != mark {
                return Err(AppError::cancelled());
            }
            tidying.now = Some(Wanted {
                text: Zeroizing::new(text.to_owned()),
                work,
                cancel: None,
                to,
            });
        }
        // Whatever is being written starts again afterwards.
        if let Some(summary) = lock(&inner.writing).as_ref() {
            summary.cancel.cancel();
        }
        inner.pause_indexing();
        self.read_again();
        inner.queue.wake();
        from.recv_timeout(patience).map_err(|_| {
            inner.forget_tidying();
            AppError::new(ErrorCode::InvalidState, "Changing the text took too long.")
                .with_action("Select less text, then try again. Your text is as it was.")
        })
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
            tidying.now.as_ref().map(|wanted| wanted.work.what())
        };
        let what = wanted.unwrap_or(Use::Dictation);
        let wanted = wanted.is_some();
        if desk.is_none() {
            *desk = self.tidy_desk(recording, what);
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
                self.model(&mut present.model, &settings, Use::Dictation, &cancel)
                    .map(|_| None)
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

    fn tidy_desk(&self, recording: bool, what: Use) -> Option<Desk> {
        if recording {
            return self.desk_beside();
        }
        let shared = self
            .fits_beside_speech(&self.store.settings().ok()?, what)
            .ok()?;
        self.queue.tidy_room(shared).map(|room| Desk {
            shared,
            ..Desk::new(room)
        })
    }

    fn tidy_with(&self, desk: &mut Desk) -> Result<Option<Zeroizing<String>>, Failure> {
        let cancel = desk.room.begin().ok_or_else(AppError::cancelled)?;
        let (text, work) = match &mut lock(&self.tidying).now {
            Some(wanted) => {
                wanted.cancel = Some(cancel.clone());
                (wanted.text.clone(), wanted.work.clone())
            }
            None => return Err(AppError::cancelled().into()),
        };
        let settings = self.store.settings()?;
        let mut mind = Mind {
            model: self.model(&mut desk.model, &settings, work.what(), &cancel)?,
            store: &self.store,
            live: None,
            cancel: &cancel,
            tell: &mut |_| {},
            near: &mut |_| vec![],
            may_see: false,
        };
        let new = match &work {
            Work::Tidy(wish) => assistant::spoken::tidy(&mut mind, &text, wish)?,
            Work::Change(request) => assistant::instruct::changed(&mut mind, &text, request)?,
            Work::Revise(revision) => assistant::revise::revised(&mut mind, &text, revision)?,
        };
        Ok(new.map(Zeroizing::new))
    }
}
