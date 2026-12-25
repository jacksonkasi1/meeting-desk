//! Search by meaning. The index is built while the Mac has nothing else to do,
//! and the same small model turns a question into a vector beside the text
//! model. Nothing here may ever make a question fail: without it, words are
//! searched alone. See docs/assistant.md.

use super::beside::fit_together;
use super::*;
use crate::assistant::{stoppable, Near};
use md_store::{NearPiece, UnreadMeeting};
use std::collections::HashMap;

/// Pieces read at once, so that whoever is more urgent waits a moment only.
const BATCH: usize = 8;
/// A meeting is read once a person has left it alone for this long.
pub(super) const QUIET: Duration = Duration::from_secs(20);
/// Whoever shows the figures hears of new ones at most this often.
const TELL_EVERY: Duration = Duration::from_secs(3);
/// How long an answer waits for the search model, which may have to be loaded.
const PATIENCE: Duration = Duration::from_secs(6);
/// Meetings that failed and are left until all others are read.
const MOST_AVOIDED: usize = 100;
/// macOS is in distress.
const DISTRESS: u32 = 4;

/// The model that makes vectors, kept between two pieces of work.
pub(super) type Search = (Choice, Box<dyn MeaningProvider>);

#[derive(Default)]
pub(super) struct Indexing {
    /// The batch being read now.
    cancel: Option<CancelToken>,
    rest: Option<Rest>,
    avoid: Vec<String>,
    told: Option<Instant>,
    /// Something is new since then.
    news: bool,
}

/// The vectors of this answer's questions. None for one that got none.
pub(super) type Known = HashMap<String, Option<Vec<f32>>>;

fn search_choice(settings: &Settings) -> Choice {
    let gpu = settings.hardware_acceleration;
    (settings.search_model.clone(), gpu)
}

/// One usable vector for each text, or a failure.
fn meanings(
    model: &mut dyn MeaningProvider,
    texts: &[String],
    of: MeaningOf,
    cancel: &CancelToken,
) -> Result<Vec<Vec<f32>>> {
    let vectors = guarded(|| model.meanings(texts, of, cancel))?;
    cancel.check()?;
    let usable = |v: &Vec<f32>| v.len() == MEANING_SIZE && v.iter().all(|n| n.is_finite());
    if vectors.len() != texts.len() || !vectors.iter().all(usable) {
        return Err(AppError::internal(
            "The search model gave an unusable answer.",
        ));
    }
    Ok(vectors)
}

impl Writer {
    pub fn search_index(&self) -> Result<SearchIndex> {
        let inner = &self.0;
        let settings = inner.store.settings()?;
        let mut index = inner.store.search_index(&settings.search_model)?;
        let (model, gpu) = search_choice(&settings);
        index.state = if !settings.search_by_meaning {
            SearchIndexState::Off
        } else if inner.providers.meaning(&model, gpu).is_err() {
            SearchIndexState::NoModel
        } else if index.indexed < index.meetings {
            SearchIndexState::Building
        } else {
            SearchIndexState::Ready
        };
        Ok(index)
    }

    /// Nothing is written afterwards: the setting is turned off in the same
    /// transaction, and every batch asks for it in its own.
    pub fn clear_search_index(&self) -> Result<()> {
        self.0.store.clear_search_index()?;
        self.0.pause_indexing();
        self.0.tell_index(true);
        self.0.queue.wake();
        Ok(())
    }

    /// Another model, or searching by meaning was turned on or off.
    pub fn settings_changed(&self) {
        {
            let mut indexing = lock(&self.0.indexing);
            indexing.rest = None;
            indexing.avoid.clear();
        }
        self.0.tell_index(true);
        self.0.queue.wake();
    }
}

impl Inner {
    /// Somebody waits for something else. The batch is read again later.
    pub(super) fn pause_indexing(&self) {
        if let Some(cancel) = &lock(&self.indexing).cancel {
            cancel.cancel();
        }
    }

    fn tell_index(&self, now: bool) {
        {
            let mut indexing = lock(&self.indexing);
            indexing.news = true;
            if !now && indexing.told.is_some_and(|at| at.elapsed() < TELL_EVERY) {
                return;
            }
            indexing.told = Some(Instant::now());
            indexing.news = false;
        }
        (self.events)(Event::SearchIndexChanged);
    }

    /// Reads one batch. Returns whether to go on at once. Only for when there
    /// is nothing else to do.
    pub(super) fn index_next(&self, desk: &mut Option<Desk>) -> bool {
        let done = guarded(|| self.index(desk)).unwrap_or_else(|e| {
            log::warn!("the search index could not be read: {:?}", e.code);
            self.index_later(Trouble::Storage);
            false
        });
        if !done && lock(&self.indexing).news {
            self.tell_index(true);
        }
        done
    }

    fn index(&self, desk: &mut Option<Desk>) -> Result<bool> {
        if self.queue.is_recording() || self.queue.is_dictating() || self.queue.rests() {
            return Ok(false);
        }
        let settings = self.store.settings()?;
        let wanted = search_choice(&settings);
        if !settings.search_by_meaning {
            if let Some(desk) = desk {
                desk.search = None;
            }
            return Ok(false);
        }
        let avoid = {
            let indexing = lock(&self.indexing);
            let rest = indexing.rest.as_ref();
            if rest.is_some_and(|r| r.holds_back(false, &wanted, Instant::now())) {
                return Ok(false);
            }
            indexing.avoid.clone()
        };
        if crate::memory_pressure() >= DISTRESS {
            return Ok(false);
        }
        // Quietly nothing without the model.
        let Ok(model) = self.providers.meaning(&wanted.0, wanted.1) else {
            return Ok(false);
        };
        let unread = self
            .store
            .next_unread(&wanted.0, BATCH, self.quiet, &avoid)?;
        let Some(unread) = unread else {
            // The pause after a failure is over too, so those get another try.
            lock(&self.indexing).avoid.clear();
            return Ok(!avoid.is_empty());
        };
        if unread.texts.is_empty() {
            if self.store.save_meanings(&unread, &[])? {
                self.tell_index(false);
            }
            return Ok(true);
        }
        if let Some(present) = desk {
            let needed = model.descriptor().memory_bytes;
            if !self.search_fits(needed, present.text_memory(), present.shared, &settings) {
                // The text model leaves when it has been idle for long enough.
                return Ok(false);
            }
        } else {
            *desk = self.queue.index_room().map(Desk::new);
        }
        let Some(present) = desk else {
            return Ok(false);
        };
        present.search.take_if(|(choice, _)| *choice != wanted);
        let (_, model) = present
            .search
            .get_or_insert_with(|| (wanted.clone(), model));
        let Some(cancel) = present.room.begin() else {
            return Ok(true);
        };
        match self.read_batch(&unread, &mut **model, &cancel) {
            Ok(saved) => {
                // Not saved: it has changed meanwhile and comes again.
                if saved {
                    lock(&self.indexing).rest = None;
                    self.tell_index(false);
                }
                Ok(true)
            }
            // Something more urgent came.
            Err(e) if e.code == ErrorCode::Cancelled => Ok(true),
            Err(e) => {
                log::warn!("a meeting could not be read for searching: {:?}", e.code);
                present.search = None;
                if e.code == ErrorCode::DiskFull || e.code == ErrorCode::StorageUnavailable {
                    self.index_later(Trouble::Storage);
                    return Ok(false);
                }
                if e.code != ErrorCode::InsufficientMemory {
                    let avoid = &mut lock(&self.indexing).avoid;
                    if avoid.len() == MOST_AVOIDED {
                        avoid.remove(0);
                    }
                    avoid.push(unread.meeting_id);
                }
                self.index_later(Trouble::Model(wanted));
                Ok(false)
            }
        }
    }

    fn index_later(&self, trouble: Trouble) {
        let mut indexing = lock(&self.indexing);
        let last = indexing.rest.take();
        let next = Rest::after(last.as_ref(), trouble, self.first_delay, Instant::now());
        indexing.rest = Some(next);
    }

    fn read_batch(
        &self,
        unread: &UnreadMeeting,
        model: &mut dyn MeaningProvider,
        cancel: &CancelToken,
    ) -> Result<bool> {
        lock(&self.indexing).cancel = Some(cancel.clone());
        // Whoever came before the line above could not interrupt this.
        let urgent = !lock(&self.questions).is_empty() || self.queue.is_dictating();
        let vectors = match urgent {
            true => Err(AppError::cancelled()),
            false => meanings(model, &unread.texts, MeaningOf::Passage, cancel),
        };
        lock(&self.indexing).cancel = None;
        self.store.save_meanings(unread, &vectors?)
    }

    /// Whether the search model has room beside what is loaded already.
    fn search_fits(&self, needed: u64, text: u64, speech: bool, settings: &Settings) -> bool {
        let speech = match speech {
            true => self.speech_memory(settings),
            false => 0,
        };
        fit_together(crate::total_memory(), speech, text + needed)
    }

    /// What is closest to a question. Nothing when anything is in the way.
    pub(super) fn near(
        &self,
        wish: &Near,
        search: &mut Option<Search>,
        known: &mut Known,
        beside: Beside,
        cancel: &CancelToken,
    ) -> Vec<NearPiece> {
        let found = || -> Result<Vec<NearPiece>> {
            let settings = self.store.settings()?;
            let model = &settings.search_model;
            if !settings.search_by_meaning || !self.store.has_meanings(model, wish.meetings)? {
                return Ok(vec![]);
            }
            let vector = known.entry(wish.question.to_owned()).or_insert_with(|| {
                self.meaning_of(wish.question, search, &settings, beside, cancel)
            });
            let Some(vector) = vector else {
                return Ok(vec![]);
            };
            self.store
                .nearest_pieces(model, vector, wish.meetings, wish.part, wish.limit)
        };
        guarded(found).unwrap_or_else(|e| {
            log::warn!("nothing was searched by meaning: {:?}", e.code);
            vec![]
        })
    }

    fn meaning_of(
        &self,
        question: &str,
        search: &mut Option<Search>,
        settings: &Settings,
        beside: Beside,
        cancel: &CancelToken,
    ) -> Option<Vec<f32>> {
        let wanted = search_choice(settings);
        let resting = |r: &Rest| r.holds_back(false, &wanted, Instant::now());
        if lock(&self.indexing).rest.as_ref().is_some_and(resting) {
            return None;
        }
        search.take_if(|(choice, _)| *choice != wanted);
        if search.is_none() {
            let model = self.providers.meaning(&wanted.0, wanted.1).ok()?;
            let needed = model.descriptor().memory_bytes;
            if crate::memory_pressure() >= DISTRESS
                || !self.search_fits(needed, beside.text, beside.speech, settings)
            {
                return None;
            }
            *search = Some((wanted.clone(), model));
        }
        let (_, model) = search.as_mut()?;
        let enough = CancelToken::default();
        let texts = [question.to_owned()];
        let result = stoppable(cancel, &enough, Some(PATIENCE), || {
            meanings(&mut **model, &texts, MeaningOf::Question, &enough)
        });
        match result {
            Ok(mut vectors) => vectors.pop(),
            // The answer itself ends.
            Err(_) if cancel.is_cancelled() => None,
            Err(e) => {
                // Also when it took too long. The next questions do not wait
                // for it again.
                log::warn!("a question was not searched by meaning: {:?}", e.code);
                *search = None;
                self.index_later(Trouble::Model(wanted));
                None
            }
        }
    }
}

/// What is in memory while a question is answered.
#[derive(Clone, Copy)]
pub(super) struct Beside {
    /// Bytes of the text model.
    pub text: u64,
    /// A speech model may be there too.
    pub speech: bool,
}
