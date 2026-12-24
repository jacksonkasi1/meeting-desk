//! Writes summaries and library plans, one at a time, when no recording, live
//! words or transcription needs the memory. The summaries still to be written
//! are in the database; a library plan has someone waiting for it.

mod rest;

use self::rest::{Choice, Rest, Trouble, FIRST_DELAY};
use crate::queue::Queue;
use crate::text;
use crate::turns::{TextRoom, Trying};
use crate::{Event, Events, Providers};
use md_store::{SavedSummary, Store, WaitingSummary};
use md_types::*;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// Meetings a request about the library can reach, newest first.
const MAX_LISTED: usize = 500;

#[derive(Clone)]
pub(crate) struct Writer(Arc<Inner>);

struct Inner {
    store: Store,
    providers: Arc<dyn Providers>,
    events: Events,
    queue: Queue,
    writing: Mutex<Option<Writing>>,
    /// At most one: the window shows one request at a time.
    plan: Mutex<Option<PlanRequest>>,
    plans: AtomicU64,
    /// Since something failed that is not about one meeting.
    rest: Mutex<Option<Rest>>,
    first_delay: Duration,
}

/// The summary being written now.
struct Writing {
    meeting_id: String,
    progress: Option<f32>,
    cancel: CancelToken,
}

#[derive(Clone)]
struct PlanRequest {
    id: u64,
    request: String,
    /// Of the present attempt; one that gave way starts again with another.
    cancel: CancelToken,
    answer: SyncSender<Result<LibraryPlan>>,
}

/// The model and the right to have it loaded. The model goes first.
struct Desk {
    model: Option<(Choice, Box<dyn TextProvider>)>,
    room: TextRoom,
}

enum Task {
    Plan(PlanRequest),
    Summary(WaitingSummary),
}

/// Why nothing was written.
enum Failure {
    /// The model could not be loaded. The next meeting would fare the same.
    Model(AppError),
    Other(AppError),
}

impl From<AppError> for Failure {
    fn from(error: AppError) -> Self {
        // Also possible once the model is loaded, and no fault of the meeting.
        match error.code {
            ErrorCode::InsufficientMemory => Self::Model(error),
            _ => Self::Other(error),
        }
    }
}

impl From<Failure> for AppError {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Model(error) | Failure::Other(error) => error,
        }
    }
}

/// Whether anything is to be written for a meeting nobody asked about.
fn wants_automatic(store: &Store, settings: &Settings, meeting_id: &str) -> Result<bool> {
    Ok(settings.auto_summary || settings.auto_title && store.title_is_free(meeting_id)?)
}

/// Queues a summary, or only a title, for a new transcript. Returns false when
/// there is nothing to do, which includes that no summary model is installed.
pub(crate) fn queue_automatic(
    store: &Store,
    providers: &dyn Providers,
    meeting_id: &str,
) -> Result<bool> {
    let settings = store.settings()?;
    if !wants_automatic(store, &settings, meeting_id)? || text_model(providers, &settings).is_err()
    {
        return Ok(false);
    }
    let current = store.summary(meeting_id)?.summary;
    if current.is_some_and(|s| !s.outdated) || !text::enough_words(&store.transcript(meeting_id)?) {
        return Ok(false);
    }
    store.queue_summary(meeting_id, false)?;
    Ok(true)
}

fn text_model(providers: &dyn Providers, settings: &Settings) -> Result<Box<dyn TextProvider>> {
    let model = providers.text(&settings.summary_model, settings.hardware_acceleration);
    model.map_err(|e| match e.code {
        ErrorCode::ModelMissing => {
            AppError::new(ErrorCode::ModelMissing, "No summary model is installed.")
                .with_action("Download a summary model in AI Models.")
        }
        _ => e,
    })
}

fn choice(settings: &Settings) -> Choice {
    let gpu = settings.hardware_acceleration;
    (settings.summary_model.clone(), gpu)
}

fn too_short() -> AppError {
    AppError::new(
        ErrorCode::InvalidInput,
        "Too little was said in this meeting to summarise it.",
    )
}

fn recording() -> AppError {
    AppError::new(
        ErrorCode::InvalidState,
        "Meetings cannot be organised during a recording.",
    )
    .with_action("Try again when the recording has ended.")
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Writer {
    pub fn new(store: Store, providers: Arc<dyn Providers>, events: Events, queue: Queue) -> Self {
        Self(Arc::new(Inner {
            store,
            providers,
            events,
            queue,
            writing: Mutex::default(),
            plan: Mutex::default(),
            plans: AtomicU64::new(0),
            rest: Mutex::default(),
            first_delay: FIRST_DELAY,
        }))
    }

    pub fn spawn(&self) {
        let inner = self.0.clone();
        let spawned = std::thread::Builder::new()
            .name("summaries".into())
            .spawn(move || inner.work());
        if spawned.is_err() {
            log::error!("the summary thread could not start");
        }
    }

    pub fn summary(&self, meeting_id: &str) -> Result<MeetingSummary> {
        let mut found = self.0.store.summary(meeting_id)?;
        if !matches!(found.state, SummaryState::Waiting) {
            return Ok(found);
        }
        let waiting = self.0.store.waiting_summary(meeting_id)?;
        if !waiting.is_some_and(|w| w.asked) && !self.0.store.settings()?.auto_summary {
            // Only a title is on its way.
            found.state = SummaryState::Idle;
        } else {
            let writing = lock(&self.0.writing);
            if let Some(w) = writing.as_ref().filter(|w| w.meeting_id == meeting_id) {
                found.state = SummaryState::Writing {
                    progress: w.progress,
                };
            }
        }
        Ok(found)
    }

    /// A person wants this summary, so every obstacle is explained.
    pub fn ask(&self, meeting_id: &str) -> Result<()> {
        let inner = &self.0;
        let transcript = inner.store.transcript(meeting_id)?;
        if transcript.segments.is_empty() {
            return Err(AppError::new(
                ErrorCode::InvalidState,
                "This meeting has no transcript yet.",
            ));
        }
        if !text::enough_words(&transcript) {
            return Err(too_short());
        }
        text_model(&*inner.providers, &inner.store.settings()?)?;
        inner.store.queue_summary(meeting_id, true)?;
        // Saving works again.
        lock(&inner.rest).take_if(|r| r.is_about_storage());
        inner.changed();
        inner.queue.wake();
        Ok(())
    }

    pub fn backlog(&self) -> Result<SummaryBacklog> {
        self.0.store.summary_backlog(text::FEWEST_LETTERS)
    }

    /// Asks for a summary of every meeting that never had one. They wait
    /// behind all others, and also for a model that cannot be loaded now.
    pub fn ask_all(&self) -> Result<()> {
        let inner = &self.0;
        text_model(&*inner.providers, &inner.store.settings()?)?;
        inner.store.queue_backlog(text::FEWEST_LETTERS)?;
        // A person is there to hear whether it works now.
        *lock(&inner.rest) = None;
        inner.changed();
        inner.queue.wake();
        Ok(())
    }

    /// Those already written stay.
    pub fn cancel_all(&self) -> Result<()> {
        let inner = &self.0;
        let present = lock(&inner.writing).as_ref().map(|w| w.meeting_id.clone());
        let ends = match &present {
            Some(id) => inner.store.waiting_summary(id)?.is_some_and(|w| w.backlog),
            None => false,
        };
        // Saved first, so that a finished answer is not kept after all.
        inner.store.drop_backlog()?;
        if let Some(w) = lock(&inner.writing).as_ref() {
            if ends && present.as_ref() == Some(&w.meeting_id) {
                w.cancel.cancel();
            }
        }
        inner.changed();
        Ok(())
    }

    /// An earlier summary stays.
    pub fn cancel(&self, meeting_id: &str) -> Result<()> {
        // Saved first, so that a finished answer is not kept after all.
        self.0.store.drop_summary_request(meeting_id)?;
        if let Some(w) = lock(&self.0.writing).as_ref() {
            if w.meeting_id == meeting_id {
                w.cancel.cancel();
            }
        }
        self.0.changed();
        Ok(())
    }

    /// Waits for the answer, ahead of every waiting summary.
    pub fn plan(&self, request: &str) -> Result<LibraryPlan> {
        let inner = &self.0;
        let request = request.trim();
        if request.is_empty() || request.chars().count() > text::MAX_REQUEST {
            return Err(AppError::new(
                ErrorCode::InvalidInput,
                "Describe what to change in up to 2,000 characters.",
            ));
        }
        if inner.queue.is_recording() {
            return Err(recording());
        }
        text_model(&*inner.providers, &inner.store.settings()?)?;
        let (answer, answered) = sync_channel(1);
        {
            let mut plan = lock(&inner.plan);
            if plan.is_some() {
                return Err(AppError::new(
                    ErrorCode::InvalidState,
                    "Another request is still being worked on.",
                ));
            }
            *plan = Some(PlanRequest {
                id: inner.plans.fetch_add(1, Ordering::Relaxed),
                request: request.to_owned(),
                cancel: CancelToken::default(),
                answer,
            });
        }
        inner.queue.wake();
        // The sender is dropped when the application quits.
        answered
            .recv()
            .unwrap_or_else(|_| Err(AppError::cancelled()))
    }

    pub fn cancel_plan(&self) {
        if let Some(plan) = lock(&self.0.plan).take() {
            plan.cancel.cancel();
            let _ = plan.answer.try_send(Err(AppError::cancelled()));
        }
    }

    /// Loads a model once to see whether it works, instead of the one in use.
    /// Skipped while something more urgent needs the memory: the first
    /// summary finds out then. Unless it failed, `choose` runs before anything
    /// else is written, so that the next summary has the new model.
    pub fn try_model(&self, id: &str, choose: impl FnOnce() -> Result<()>) -> Result<()> {
        let inner = &self.0;
        let gpu = inner.store.settings()?.hardware_acceleration;
        let Some(trying) = Trying::start(&inner.queue) else {
            return Err(AppError::new(
                ErrorCode::InvalidState,
                "Another model is being tried right now.",
            )
            .with_action("Try again in a moment."));
        };
        let room = inner.queue.trial_room(&trying);
        if let Some(cancel) = room.as_ref().and_then(TextRoom::begin) {
            match guarded(|| load(&mut *inner.providers.text(id, gpu)?, &cancel)) {
                // A recording or a transcription came in between.
                Err(e) if e.code == ErrorCode::Cancelled => {}
                Err(e) => return Err(e),
                // Whatever kept it from loading before is gone.
                Ok(()) => {
                    lock(&inner.rest).take_if(|r| !r.is_about_storage());
                }
            }
        }
        // Whoever is more urgent need not wait for the disk.
        drop(room);
        choose()
    }

    pub fn is_writing(&self) -> bool {
        lock(&self.0.writing).is_some() || lock(&self.0.plan).is_some()
    }
}

impl Inner {
    fn changed(&self) {
        (self.events)(Event::SummariesChanged);
    }

    fn work(&self) {
        let mut desk: Option<Desk> = None;
        let mut idle_since = Instant::now();
        while !self.queue.is_stopping() {
            let busy = self.queue.is_recording();
            if desk.take_if(|d| busy || d.room.is_recalled()).is_some() {
                self.changed();
            }
            if busy {
                self.answer_plan(None, Err(recording()));
            }
            if let Some(task) = self.next() {
                if desk.is_none() {
                    desk = self
                        .queue
                        .text_room()
                        .map(|room| Desk { model: None, room });
                }
                if let Some(present) = &mut desk {
                    if !self.run(task, present) {
                        desk = None;
                        self.changed();
                    }
                    idle_since = Instant::now();
                    continue;
                }
            } else {
                self.queue.text_turn().want(false);
                let keep = self.store.settings().map_or(0, |s| s.idle_unload_seconds);
                let idle = idle_since.elapsed() >= Duration::from_secs(keep.into());
                if idle && desk.take().is_some() {
                    self.changed();
                }
            }
            self.queue.pause();
        }
        // Whoever still waits is told that nothing will come.
        self.answer_plan(None, Err(AppError::cancelled()));
    }

    fn next(&self) -> Option<Task> {
        if let Some(plan) = lock(&self.plan).clone() {
            return Some(Task::Plan(plan));
        }
        let next = self.store.next_summary().and_then(|waiting| {
            let chosen = choice(&self.store.settings()?);
            let rest = lock(&self.rest);
            Ok(waiting.filter(|w| {
                !rest
                    .as_ref()
                    .is_some_and(|r| r.holds_back(w.asked && !w.backlog, &chosen, Instant::now()))
            }))
        });
        match next {
            Ok(waiting) => waiting.map(Task::Summary),
            Err(e) => {
                log::error!("the waiting summaries could not be read: {:?}", e.code);
                None
            }
        }
    }

    /// Returns whether to go on with this desk.
    fn run(&self, task: Task, desk: &mut Desk) -> bool {
        match task {
            Task::Plan(plan) => {
                let result = guarded(|| self.write_plan(&plan, desk));
                // Interrupted for something more urgent: it runs again, unless
                // that is a recording, which `work` answers.
                let cancelled =
                    matches!(&result, Err(Failure::Other(e)) if e.code == ErrorCode::Cancelled);
                let loaded = !matches!(result, Err(Failure::Model(_)));
                if !(cancelled && desk.room.is_recalled()) {
                    self.answer_plan(Some(plan.id), result.map_err(Into::into));
                }
                loaded
            }
            Task::Summary(waiting) => {
                let result = guarded(|| self.write_summary(&waiting, desk));
                let used = desk.model.as_ref().map(|(choice, _)| choice.clone());
                *lock(&self.writing) = None;
                let go_on = match result {
                    Ok(titled) => {
                        if titled {
                            (self.events)(Event::MeetingsChanged);
                            (self.events)(Event::JobsChanged);
                        }
                        true
                    }
                    Err(failure) => self.not_written(&waiting.meeting_id, failure, used),
                };
                self.changed();
                go_on
            }
        }
    }

    /// Ends this request, or whichever there is. One that a person cancelled
    /// is gone already and may have been followed by another.
    fn answer_plan(&self, only: Option<u64>, answer: Result<LibraryPlan>) {
        let mut plan = lock(&self.plan);
        if let Some(plan) = plan.take_if(|p| only.is_none_or(|id| p.id == id)) {
            let _ = plan.answer.try_send(answer);
        }
    }

    /// Returns whether another meeting could fare better.
    fn not_written(&self, id: &str, failure: Failure, used: Option<Choice>) -> bool {
        let settled = self.settle(id, &failure);
        let trouble = match (settled, failure) {
            (Err(e), _) => Some((Trouble::Storage, e, true)),
            (Ok(told), Failure::Model(e)) => {
                // Without one, it failed before there was anything to load.
                let model = used.or_else(|| self.store.settings().ok().map(|s| choice(&s)));
                Some((Trouble::Model(model.unwrap_or_default()), e, !told))
            }
            (Ok(_), Failure::Other(_)) => None,
        };
        let Some((trouble, error, tell)) = trouble else {
            return true;
        };
        log::warn!("summaries have to wait: {:?}", error.code);
        let storage = trouble == Trouble::Storage;
        let mut rest = lock(&self.rest);
        let mut next = Rest::after(rest.as_ref(), trouble, self.first_delay, Instant::now());
        let tell = tell && next.tell();
        *rest = Some(next);
        drop(rest);
        if tell {
            let (message, action) = if storage {
                (
                    "A summary could not be saved. It will be tried again later.",
                    "Check that the disk is available and has free space.",
                )
            } else {
                (
                    "The summary model could not be loaded. The waiting summaries will be tried again later.",
                    "Close other apps, or choose a smaller summary model in AI Models.",
                )
            };
            let action = error.action.unwrap_or_else(|| action.into());
            let notice = AppError::new(error.code, message).with_action(action);
            (self.events)(Event::Notice(notice));
        }
        false
    }

    /// Notes what became of a meeting whose summary was not written. Fails
    /// when that cannot be saved, or the summary could not. Returns whether a
    /// person is told by the state of the summary.
    fn settle(&self, id: &str, failure: &Failure) -> Result<bool> {
        // Asked for again: a person may want it by now, or not any more.
        let Some(waiting) = self.store.waiting_summary(id)? else {
            return Ok(false);
        };
        let error = match failure {
            Failure::Model(e) | Failure::Other(e) => e,
        };
        match (failure, error.code) {
            // Goes on later.
            (_, ErrorCode::Cancelled) => return Ok(false),
            // The next summary could not be saved either.
            (Failure::Other(_), ErrorCode::DiskFull) => return Err(error.clone()),
            _ if waiting.asked && !waiting.backlog => {}
            (Failure::Model(_), _) => return Ok(false),
            // Nobody has to know that a meeting was not worth a summary, that
            // there is no model any more, or that a title was not found.
            (_, ErrorCode::ModelMissing | ErrorCode::InvalidInput) => {
                self.store.drop_summary_request(id)?;
                return Ok(false);
            }
            _ if !waiting.asked && !self.store.settings()?.auto_summary => {
                self.store.drop_summary_request(id)?;
                return Ok(false);
            }
            _ => {}
        }
        log::warn!("a summary failed: {:?}", error.code);
        self.store.fail_summary(id, error)?;
        Ok(true)
    }

    /// Returns whether the meeting got a new title.
    fn write_summary(&self, waiting: &WaitingSummary, desk: &mut Desk) -> Result<bool, Failure> {
        let id = &waiting.meeting_id;
        let cancel = desk.room.begin().ok_or_else(AppError::cancelled)?;
        *lock(&self.writing) = Some(Writing {
            meeting_id: id.clone(),
            progress: None,
            cancel: cancel.clone(),
        });
        // Given up between being chosen and being noted above.
        let Some(waiting) = self.store.waiting_summary(id)? else {
            return Err(AppError::cancelled().into());
        };
        self.changed();
        let settings = self.store.settings()?;
        if !waiting.asked && !wants_automatic(&self.store, &settings, id)? {
            self.store.drop_summary_request(id)?;
            return Ok(false);
        }
        let transcript = self.store.transcript(id)?;
        if !text::enough_words(&transcript) {
            return Err(too_short().into());
        }
        let model = self.model(desk, &settings, &cancel)?;
        let used = UsedModel {
            id: model.descriptor().id.clone(),
            name: Some(model.descriptor().name.clone()),
        };
        let mut progress = |done: f32| {
            if let Some(w) = lock(&self.writing).as_mut() {
                w.progress = Some(done);
            }
            self.changed();
        };
        let written = text::write(model, &transcript, &cancel, &mut progress)?;
        let summary = Summary {
            overview: written.overview,
            key_points: written.key_points,
            decisions: written.decisions,
            actions: written.actions,
            at_ms: crate::retention::now_ms(),
            model: used,
            outdated: false,
        };
        // Read again: writing takes minutes.
        let settings = self.store.settings()?;
        let title = written.title.filter(|_| settings.auto_title);
        let saved = self.store.save_summary(
            &transcript,
            &summary,
            title.as_deref(),
            settings.auto_summary,
        )?;
        lock(&self.rest).take_if(|r| r.is_about_storage());
        Ok(saved == SavedSummary::Kept { titled: true })
    }

    fn write_plan(&self, plan: &PlanRequest, desk: &mut Desk) -> Result<LibraryPlan, Failure> {
        let cancel = desk.room.begin().ok_or_else(AppError::cancelled)?;
        match lock(&self.plan).as_mut().filter(|p| p.id == plan.id) {
            Some(waiting) => waiting.cancel = cancel.clone(),
            None => return Err(AppError::cancelled().into()),
        }
        let settings = self.store.settings()?;
        let entries = self.store.library_entries(MAX_LISTED)?;
        let folders = self.store.folders()?;
        let model = self.model(desk, &settings, &cancel)?;
        let found = text::plan(model, &plan.request, &entries, &folders, &cancel)?;
        Ok(self.store.trim_plan(found)?)
    }

    /// The chosen model, loaded, so that a failure to load it is not taken for
    /// one of the meeting.
    fn model<'a>(
        &self,
        desk: &'a mut Desk,
        settings: &Settings,
        cancel: &CancelToken,
    ) -> Result<&'a mut dyn TextProvider, Failure> {
        let wanted = choice(settings);
        // The old one goes before the new one comes.
        desk.model.take_if(|(present, _)| *present != wanted);
        let (_, model) = match &mut desk.model {
            Some(present) => present,
            empty => {
                let model = text_model(&*self.providers, settings).map_err(not_loaded)?;
                empty.insert((wanted, model))
            }
        };
        load(&mut **model, cancel).map_err(not_loaded)?;
        lock(&self.rest).take_if(|r| !r.is_about_storage());
        Ok(&mut **model)
    }
}

fn not_loaded(error: AppError) -> Failure {
    match error.code {
        // Without a model nothing is waited for.
        ErrorCode::Cancelled | ErrorCode::ModelMissing => Failure::Other(error),
        _ => Failure::Model(error),
    }
}

/// Unlike `ModelProvider::load` this can be cancelled. Quick when it is loaded.
fn load(model: &mut dyn TextProvider, cancel: &CancelToken) -> Result<()> {
    model.count_tokens("a", cancel).map(|_| ())
}

/// A fault in reading one answer must not end the thread.
fn guarded<T, E: From<AppError>>(work: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
    catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|_| {
        Err(AppError::internal("Writing stopped because of an internal fault.").into())
    })
}

#[cfg(test)]
mod tests;
