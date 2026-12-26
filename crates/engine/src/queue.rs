//! The persistent background queue. Jobs live in the database; this module
//! only decides when to run them.

mod listeners;

use crate::live::Choice;
use crate::pipeline::{Pipeline, Progress};
use crate::retention::{self, is_open};
use crate::turns::{TextRoom, TextTurn, Trying};
use crate::voice::{self, Speech};
use crate::{writer, Event, Events, Providers};
pub use listeners::LiveRoom;
use listeners::{Kind, Listeners};
use md_store::{JobUpdate, Store};
use md_types::*;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

const MAX_WORKERS: u32 = 2;
/// Progress reaches the database and UI at most this often.
const REPORT_EVERY: Duration = Duration::from_millis(500);

#[derive(Clone)]
pub struct Queue(Arc<Inner>);

struct Inner {
    store: Store,
    providers: Arc<dyn Providers>,
    events: Events,
    /// Cancellation for jobs being processed now, by job id.
    running: Mutex<HashMap<String, (String, CancelToken)>>,
    wake: Condvar,
    recording: AtomicBool,
    /// They have the models to themselves.
    listeners: Listeners,
    /// Jobs interrupted to make room, to be queued again.
    gave_way: Mutex<HashSet<String>>,
    /// The speech model each worker keeps loaded between jobs.
    holding: Mutex<[Option<Choice>; MAX_WORKERS as usize]>,
    text: TextTurn,
    stopping: AtomicBool,
    /// What the waiting meetings were last said to wait for, as told to the
    /// pages. See [`told`].
    waits: AtomicU8,
}

/// [`JobWait`] as one number, 0 for nothing.
fn told(wait: Option<JobWait>) -> u8 {
    match wait {
        None => 0,
        Some(JobWait::Dictation) => 1,
        Some(JobWait::Recording) => 2,
    }
}

type Loaded = Option<(Choice, Box<dyn SpeechToTextProvider>)>;

impl Queue {
    pub fn new(store: Store, providers: Arc<dyn Providers>, events: Events) -> Self {
        Self(Arc::new(Inner {
            store,
            providers,
            events,
            running: Mutex::default(),
            wake: Condvar::new(),
            recording: AtomicBool::new(false),
            listeners: Listeners::default(),
            gave_way: Mutex::default(),
            holding: Default::default(),
            text: TextTurn::default(),
            stopping: AtomicBool::new(false),
            waits: AtomicU8::new(0),
        }))
    }

    pub fn spawn(&self) {
        for index in 0..MAX_WORKERS {
            let inner = self.0.clone();
            let spawned = std::thread::Builder::new()
                .name(format!("processing-{index}"))
                .spawn(move || inner.work(index));
            if spawned.is_err() {
                log::error!("a processing thread could not start");
            }
        }
    }

    pub fn enqueue_with(
        &self,
        meeting_id: &str,
        prepare: impl FnOnce(&str) -> Result<()>,
    ) -> Result<Job> {
        // Holding the lock keeps a worker from claiming the job before its
        // details are saved.
        let guard = self.0.running();
        let job = self.0.store.enqueue(meeting_id)?;
        prepare(&job.id)?;
        // It may already be running.
        if job.state == JobState::Queued {
            self.0
                .store
                .set_meeting_status(meeting_id, MeetingStatus::Queued)?;
        }
        drop(guard);
        self.changed();
        Ok(job)
    }

    pub fn retry(&self, job_id: &str) -> Result<()> {
        let job = self.0.store.job(job_id)?;
        if is_open(job.state) && job.state != JobState::Interrupted {
            return Err(AppError::new(
                ErrorCode::InvalidState,
                "This job is already in the queue.",
            ));
        }
        if !job.can_retry {
            return Err(crate::engine::audio_gone());
        }
        self.0.store.requeue(job_id)?;
        self.0
            .store
            .set_meeting_status(&job.meeting_id, MeetingStatus::Queued)?;
        self.changed();
        Ok(())
    }

    pub fn cancel(&self, job_id: &str) -> Result<()> {
        let running = self.0.running();
        if let Some((_, token)) = running.get(job_id) {
            self.0.gave_way().remove(job_id);
            token.cancel();
            return Ok(());
        }
        let job = self.0.store.job(job_id)?;
        if is_open(job.state) {
            self.0
                .finish(&job, JobState::Cancelled, MeetingStatus::Cancelled, None)?;
        }
        drop(running);
        self.changed();
        Ok(())
    }

    /// Stops any work on a meeting and waits until its files are not in use.
    pub fn cancel_meeting(&self, meeting_id: &str) -> Result<()> {
        self.without_work(meeting_id, || Ok(()))
    }

    /// The same, and calls `then` before any job can start.
    pub fn without_work<T>(&self, meeting_id: &str, then: impl FnOnce() -> Result<T>) -> Result<T> {
        let mut running = self.0.running();
        let deadline = Instant::now() + Duration::from_secs(20);
        while let Some((job, (_, token))) = running.iter().find(|(_, (m, _))| m == meeting_id) {
            self.0.gave_way().remove(job);
            token.cancel();
            if Instant::now() > deadline {
                return Err(AppError::new(
                    ErrorCode::InvalidState,
                    "Processing has not stopped yet.",
                )
                .with_action("Try again in a moment."));
            }
            let wait = Duration::from_millis(200);
            running = self
                .0
                .wake
                .wait_timeout(running, wait)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        then()
    }

    /// Requeues work cut off by a quit or crash, keeping its checkpoints.
    pub fn resume_interrupted(&self) -> Result<()> {
        self.0.store.interrupted_on_startup()?;
        for job in self.0.store.jobs()? {
            if job.state == JobState::Interrupted {
                if job.can_retry {
                    self.retry(&job.id)?;
                } else {
                    self.0.finish(
                        &job,
                        JobState::Failed,
                        MeetingStatus::Failed,
                        Some(crate::engine::audio_gone()),
                    )?;
                }
            }
        }
        Ok(())
    }

    pub fn set_recording(&self, on: bool) {
        {
            // `text_room` decides under the same lock, so it either sees the
            // recording or has taken the room that is recalled here.
            let _running = self.0.running();
            self.0.recording.store(on, Ordering::Release);
            if on {
                self.0.text.recall();
            }
        }
        self.wake();
    }

    pub fn is_running(&self) -> bool {
        !self.0.running().is_empty()
    }

    /// The jobs, each waiting one with what it waits for besides its turn.
    pub fn jobs(&self) -> Result<Vec<Job>> {
        let mut jobs = self.0.store.jobs()?;
        let wait = self.0.waits_for();
        for job in jobs.iter_mut().filter(|j| j.state == JobState::Queued) {
            job.waits_for = wait;
        }
        Ok(jobs)
    }

    /// During a recording or its live words only questions are answered.
    pub(crate) fn is_recording(&self) -> bool {
        self.0.recording.load(Ordering::Acquire) || self.is_live()
    }

    pub(crate) fn is_stopping(&self) -> bool {
        self.0.stopping.load(Ordering::Acquire)
    }

    pub(crate) fn text_turn(&self) -> &TextTurn {
        &self.0.text
    }

    /// Room for the text model, once nothing else needs the memory. Idle
    /// speech models are asked to leave; try again after [`Self::pause`].
    /// What nobody waits for also rests a while after a dictation.
    pub(crate) fn text_room(&self, awaited: bool) -> Option<TextRoom> {
        let running = self.0.running();
        let busy = self.is_busy(&running) || !awaited && self.0.listeners.rests();
        self.0.text.want(!busy);
        if busy || self.0.text.is_trying() {
            return None;
        }
        if self.0.is_holding() {
            self.wake();
            return None;
        }
        self.0.text.take();
        drop(running);
        Some(TextRoom(self.clone()))
    }

    /// Room for reading meetings into the search index. Idle speech models are
    /// not asked to leave for that: they go by themselves after a while.
    pub(crate) fn index_room(&self) -> Option<TextRoom> {
        let running = self.0.running();
        let text = &self.0.text;
        if self.is_busy(&running)
            || self.0.listeners.rests()
            || self.0.is_holding()
            || text.is_trying()
            || text.is_held()
        {
            return None;
        }
        text.take();
        drop(running);
        Some(TextRoom(self.clone()))
    }

    /// Live words of a meeting are shown, or about to be.
    pub(crate) fn is_live(&self) -> bool {
        self.0.listeners.has(Kind::Meeting)
    }

    /// Room for the text model while a meeting is recorded. Only a job, or a
    /// speech model it left behind, is in the way; whether the live words
    /// leave enough memory is for the caller to know.
    pub(crate) fn room_beside(&self) -> Option<TextRoom> {
        let running = self.0.running();
        let settings = self.0.store.settings().ok()?;
        let job = !running.is_empty()
            || !self.is_live()
                && settings.process_while_recording
                && self.0.store.job_is_waiting().unwrap_or(true);
        let dictating = self.0.listeners.has(Kind::Dictation);
        let busy = job || dictating || self.is_stopping() || self.0.text.is_trying();
        self.0.text.want(!busy);
        if busy || self.0.text.is_held() {
            return None;
        }
        if self.0.is_holding() {
            self.wake();
            return None;
        }
        self.0.text.take();
        drop(running);
        Some(TextRoom(self.clone()))
    }

    /// The room for trying a model, taken from the writer if need be. None
    /// when something more urgent has it or it does not get free.
    pub(crate) fn trial_room(&self, _trying: &Trying) -> Option<TextRoom> {
        let deadline = Instant::now() + Duration::from_secs(20);
        while Instant::now() < deadline {
            let running = self.0.running();
            if self.is_busy(&running) {
                return None;
            }
            if !self.0.is_holding() && !self.0.text.is_held() {
                self.0.text.take();
                drop(running);
                return Some(TextRoom(self.clone()));
            }
            self.0.text.recall();
            self.wake();
            let wait = Duration::from_millis(100);
            drop(self.0.wake.wait_timeout(running, wait));
        }
        None
    }

    /// Whether something more urgent than writing needs the memory.
    fn is_busy(&self, running: &HashMap<String, (String, CancelToken)>) -> bool {
        !running.is_empty()
            || self.is_recording()
            || self.0.listeners.has(Kind::Dictation)
            || self.is_stopping()
            || self.0.store.job_is_waiting().unwrap_or(true)
    }

    /// Waits until something changes, or for a moment.
    pub(crate) fn pause(&self) {
        let guard = self.0.running();
        drop(self.0.wake.wait_timeout(guard, Duration::from_secs(1)));
    }

    pub fn wake(&self) {
        self.0.wake.notify_all();
    }

    pub fn shutdown(&self) {
        self.0.stopping.store(true, Ordering::Release);
        let mut running = self.0.running();
        let deadline = Instant::now() + Duration::from_secs(5);
        while (!running.is_empty()
            || self.0.text.is_held()
            || self.0.listeners.has(Kind::Dictation)
            || self.0.listeners.is_keeping())
            && Instant::now() < deadline
        {
            running.values().for_each(|(_, token)| token.cancel());
            self.0.text.recall();
            self.0.wake.notify_all();
            let wait = Duration::from_millis(100);
            running = self
                .0
                .wake
                .wait_timeout(running, wait)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        self.0.wake.notify_all();
    }

    fn changed(&self) {
        self.wake();
        (self.0.events)(Event::JobsChanged);
        (self.0.events)(Event::MeetingsChanged);
    }
}

impl Inner {
    fn running(&self) -> MutexGuard<'_, HashMap<String, (String, CancelToken)>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn gave_way(&self) -> MutexGuard<'_, HashSet<String>> {
        self.gave_way.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What keeps every waiting meeting from being written now, if anything
    /// does. The same conditions as in [`Self::claim`].
    fn waits_for(&self) -> Option<JobWait> {
        let listeners = &self.listeners;
        if listeners.takes_the_models(Kind::Dictation) || listeners.rests() {
            return Some(JobWait::Dictation);
        }
        let alone = || {
            self.store
                .settings()
                .is_ok_and(|s| !s.process_while_recording)
        };
        let recording = self.recording.load(Ordering::Acquire) && alone();
        (listeners.takes_the_models(Kind::Meeting) || recording).then_some(JobWait::Recording)
    }

    /// Tells the pages when the reason for waiting is another one.
    fn tell_wait(&self) {
        let waiting = self.store.job_is_waiting().unwrap_or(false);
        let now = told(self.waits_for().filter(|_| waiting));
        if self.waits.swap(now, Ordering::AcqRel) != now {
            (self.events)(Event::JobsChanged);
        }
    }

    fn is_holding(&self) -> bool {
        self.holding().iter().any(Option::is_some) || self.listeners.is_keeping()
    }

    fn holding(&self) -> MutexGuard<'_, [Option<Choice>; MAX_WORKERS as usize]> {
        self.holding.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn work(&self, index: u32) {
        let mut speech: Loaded = None;
        let mut idle_since = Instant::now();
        while !self.stopping.load(Ordering::Acquire) {
            let next = self.claim(index);
            if let Some((job, token)) = next {
                self.process(&job, &token, &mut speech);
                // Before the job is gone, so that nobody misses it.
                self.holding()[index as usize] = speech.as_ref().map(|s| s.0.clone());
                self.running().remove(&job.id);
                self.wake.notify_all();
                (self.events)(Event::JobsChanged);
                (self.events)(Event::MeetingsChanged);
                idle_since = Instant::now();
                continue;
            }
            self.tell_wait();
            let keep = self.store.settings().map_or(0, |s| s.idle_unload_seconds);
            let idle = idle_since.elapsed() >= Duration::from_secs(keep.into());
            let leaves = |model: &Choice| {
                idle || self.text.is_wanted() || self.listeners.need_other_than(model)
            };
            if let Some((_, mut model)) = speech.take_if(|s| leaves(&s.0)) {
                model.unload();
                self.holding()[index as usize] = None;
                self.wake.notify_all();
            }
            let guard = self.running();
            // Timed, so idle unloading and missed wake-ups are both handled.
            drop(self.wake.wait_timeout(guard, Duration::from_secs(2)));
        }
    }

    fn claim(&self, index: u32) -> Option<(Job, CancelToken)> {
        let settings = self.store.settings().ok()?;
        if index >= settings.max_concurrent_jobs.clamp(1, MAX_WORKERS) {
            return None;
        }
        let mut running = self.running();
        if self.listeners.has_the_models()
            || self.listeners.rests()
            || self.recording.load(Ordering::Acquire) && !settings.process_while_recording
        {
            return None;
        }
        if self.text.is_held() {
            if self.store.job_is_waiting().unwrap_or(false) {
                self.text.recall();
                self.wake.notify_all();
            }
            return None;
        }
        if self.listeners.is_keeping() {
            // A job also loads other models, so it starts with free memory.
            if self.store.job_is_waiting().unwrap_or(false) {
                self.listeners.release_kept();
                self.wake.notify_all();
            }
            return None;
        }
        match self.store.claim_next() {
            Ok(Some(job)) => {
                let token = CancelToken::default();
                running.insert(job.id.clone(), (job.meeting_id.clone(), token.clone()));
                Some((job, token))
            }
            Ok(None) => None,
            Err(e) => {
                log::error!("the queue could not be read: {:?}", e.code);
                None
            }
        }
    }

    fn process(&self, job: &Job, cancel: &CancelToken, speech: &mut Loaded) {
        let mut report = Report::new(self, job);
        let run = std::panic::AssertUnwindSafe(|| self.run(job, cancel, speech, &mut report));
        let result = std::panic::catch_unwind(run).unwrap_or_else(|_| {
            Err(AppError::internal(
                "Processing stopped because of an internal fault.",
            ))
        });
        let result = report.flush().and(result);
        let gave_way = self.gave_way().remove(&job.id);
        let saved = match result {
            Ok(outcome) => {
                let status = if outcome.needs_review {
                    MeetingStatus::NeedsReview
                } else {
                    MeetingStatus::Ready
                };
                self.finish(job, JobState::Completed, status, None)
                    .and_then(|()| self.store.clear_checkpoints(&job.id))
                    // The draft heard while recording has been replaced.
                    .and_then(|()| self.store.clear_live_words(&job.meeting_id))
                    .and_then(|()| {
                        self.summarise_later(&job.meeting_id);
                        self.dispose_if_due(&job.meeting_id)
                    })
            }
            // Left as it was; it resumes at next launch.
            Err(_) if self.stopping.load(Ordering::Acquire) => Ok(()),
            Err(e) if e.code == ErrorCode::Cancelled && gave_way => self
                .store
                .update_job(
                    &job.id,
                    JobUpdate {
                        state: Some(JobState::Interrupted),
                        ..Default::default()
                    },
                )
                .and_then(|()| self.store.requeue(&job.id))
                .and_then(|()| {
                    self.store
                        .set_meeting_status(&job.meeting_id, MeetingStatus::Queued)
                }),
            Err(e) if e.code == ErrorCode::Cancelled => {
                self.finish(job, JobState::Cancelled, MeetingStatus::Cancelled, None)
            }
            Err(e) => {
                log::warn!("processing failed: {:?}", e.code);
                // A model that failed is reloaded from scratch next time.
                if let Some((_, mut model)) = speech.take() {
                    model.unload();
                }
                self.finish(job, JobState::Failed, MeetingStatus::Failed, Some(e))
            }
        };
        if let Err(e) = saved {
            (self.events)(Event::Notice(e));
        }
    }

    fn run(
        &self,
        job: &Job,
        cancel: &CancelToken,
        loaded: &mut Loaded,
        report: &mut Report,
    ) -> Result<crate::pipeline::Outcome> {
        let settings = self.store.settings()?;
        let meeting = self.store.meeting(&job.meeting_id)?;
        self.store
            .set_meeting_status(&meeting.id, MeetingStatus::Processing)?;
        let added = meeting.origin == MeetingOrigin::Imported;
        let wanted = voice::chosen(&settings, Speech::Finished { added })?.unwrap_or_else(|| {
            let gpu = settings.hardware_acceleration;
            (settings.speech_model.clone(), gpu)
        });
        if loaded.as_ref().is_none_or(|(choice, _)| *choice != wanted) {
            if let Some((_, mut old)) = loaded.take() {
                old.unload();
            }
            let model = self.providers.speech(&wanted.0, wanted.1)?;
            *loaded = Some((wanted, model));
        }
        let Some((_, speech)) = loaded.as_mut() else {
            return Err(AppError::internal("The speech model is not available."));
        };
        Pipeline {
            store: &self.store,
            providers: &*self.providers,
            settings: &settings,
            job,
            meeting: &meeting,
            cancel,
        }
        .run(speech.as_mut(), report)
    }

    /// The transcript is good without a summary, so a failure here must not
    /// keep the audio from being removed.
    fn summarise_later(&self, meeting_id: &str) {
        match writer::queue_automatic(&self.store, &*self.providers, meeting_id) {
            Ok(true) => (self.events)(Event::SummariesChanged),
            Ok(false) => {}
            Err(e) => log::warn!("a summary was not queued: {:?}", e.code),
        }
    }

    fn dispose_if_due(&self, meeting_id: &str) -> Result<()> {
        let policy = self.store.settings()?.retention;
        if policy == RetentionPolicy::AfterTranscription
            && retention::has_words(&self.store, meeting_id)?
        {
            retention::dispose(&self.store, meeting_id)?;
        }
        Ok(())
    }

    /// A meeting that already has a transcript keeps it, and its usable
    /// status, when a later attempt fails or is cancelled.
    fn finish(
        &self,
        job: &Job,
        state: JobState,
        status: MeetingStatus,
        error: Option<AppError>,
    ) -> Result<()> {
        self.store.update_job(
            &job.id,
            JobUpdate {
                state: Some(state),
                error: Some(error),
                remaining_ms: Some(None),
                ..Default::default()
            },
        )?;
        let status = if state == JobState::Completed {
            status
        } else {
            let segments = self.store.transcript(&job.meeting_id)?.segments;
            match segments.iter().any(|s| !s.review.is_empty()) {
                _ if segments.is_empty() => status,
                true => MeetingStatus::NeedsReview,
                false => MeetingStatus::Ready,
            }
        };
        self.store.set_meeting_status(&job.meeting_id, status)
    }
}

/// Saves measured progress and estimates the time left in the stage.
struct Report<'a> {
    inner: &'a Inner,
    job: &'a Job,
    stage_started: Instant,
    first: Option<f32>,
    saved: Instant,
}

impl<'a> Report<'a> {
    fn new(inner: &'a Inner, job: &'a Job) -> Self {
        let now = Instant::now();
        Self {
            inner,
            job,
            stage_started: now,
            first: None,
            saved: now,
        }
    }

    fn save(&mut self, mut update: JobUpdate) -> Result<()> {
        update.add_elapsed_ms = Some(self.saved.elapsed().as_millis() as i64);
        self.saved = Instant::now();
        self.inner.store.update_job(&self.job.id, update)?;
        (self.inner.events)(Event::JobsChanged);
        Ok(())
    }

    fn flush(&mut self) -> Result<()> {
        self.save(JobUpdate::default())
    }
}

impl Progress for Report<'_> {
    fn stage(&mut self, state: JobState) -> Result<()> {
        self.stage_started = Instant::now();
        self.first = None;
        let progress = if state == JobState::Aligning {
            None
        } else {
            Some(0.0)
        };
        self.save(JobUpdate {
            state: Some(state),
            progress: Some(progress),
            remaining_ms: Some(None),
            ..Default::default()
        })
    }

    fn advance(&mut self, fraction: f32) -> Result<()> {
        let fraction = fraction.clamp(0.0, 1.0);
        // Work restored from checkpoints is instant and would distort the rate.
        let first = *self.first.get_or_insert_with(|| {
            self.stage_started = Instant::now();
            fraction
        });
        if self.saved.elapsed() < REPORT_EVERY && fraction < 1.0 {
            return Ok(());
        }
        let spent = self.stage_started.elapsed();
        let remaining = (spent > Duration::from_secs(5) && fraction - first > 0.01)
            .then(|| (spent.as_millis() as f32 * (1.0 - fraction) / (fraction - first)) as i64);
        self.save(JobUpdate {
            progress: Some(Some(fraction)),
            remaining_ms: Some(remaining),
            ..Default::default()
        })
    }
}
