use crate::assistant::LiveWords;
use crate::dictation::{prepared, Dictated, DictationEvent, Dictations};
use crate::live::{self, kept, Live};
use crate::pipeline::ImportSource;
use crate::queue::Queue;
use crate::session::{Session, Subject};
use crate::voice::WithServices;
use crate::writer::Writer;
use crate::{retention, Providers};
use md_store::{Moment, NewMeeting, Store};
use md_types::*;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};
use std::time::Duration;

#[derive(Debug, Clone)]
pub enum Event {
    MeetingsChanged,
    JobsChanged,
    SummariesChanged,
    /// At most every few seconds while the index grows.
    SearchIndexChanged,
    /// The conversation in which a question, an answer or a change is new or
    /// has another state.
    AssistantChanged(String),
    AssistantWriting(AssistantWriting),
    Recording(Option<RecordingStatus>),
    Live(LiveTranscript),
    Dictation(DictationEvent),
    Notice(AppError),
}

pub type Events = Arc<dyn Fn(Event) + Send + Sync>;

/// The application without its window. Cheap to clone.
#[derive(Clone)]
pub struct Engine {
    pub store: Store,
    events: Events,
    pub(crate) queue: Queue,
    pub(crate) writer: Writer,
    dictations: Dictations,
    session: Arc<Mutex<Option<Session>>>,
    /// Held while a recording starts or stops, so that the two never overlap.
    changing: Arc<Mutex<()>>,
    providers: Arc<dyn Providers>,
    live: Arc<Mutex<Preview>>,
    /// Held from the check of a proposal until it is made, so that two clicks
    /// make it once.
    pub(crate) applying: Arc<Mutex<()>>,
    /// Held while a meeting enters or leaves the Trash, so that one being
    /// restored is never deleted at the same moment.
    binning: Arc<Mutex<()>>,
    /// Dropping it ends the retention thread, which holds the store open.
    retention: Arc<Mutex<Option<std::sync::mpsc::Sender<()>>>>,
}

/// At most one live preview: the running one, or the last one shown.
#[derive(Default)]
struct Preview {
    running: Option<Live>,
    /// Its last words may still be arriving.
    last: Option<Arc<Mutex<LiveTranscript>>>,
}

/// Takes a meeting away with all that is held of it, for good or to the Trash,
/// in the same way whether a person wants it or its time has come.
pub(crate) struct Eraser {
    store: Store,
    events: Events,
    queue: Queue,
    writer: Writer,
    live: Arc<Mutex<Preview>>,
    binning: Arc<Mutex<()>>,
}

impl Eraser {
    pub fn erase(&self, id: &str) -> Result<()> {
        self.take(id, || self.store.delete_meeting(id))
    }

    pub fn trash(&self, id: &str) -> Result<()> {
        let _binning = self.binning();
        self.take(id, || {
            self.queue.without_work(id, || self.store.trash_meeting(id))
        })
    }

    /// Only one that is in the Trash.
    pub fn erase_trashed(&self, id: &str) -> Result<()> {
        let _binning = self.binning();
        self.store.check_trashed(id)?;
        self.erase(id)
    }

    fn binning(&self) -> MutexGuard<'_, ()> {
        self.binning.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn take(&self, id: &str, remove: impl FnOnce() -> Result<()>) -> Result<()> {
        // First, so that a job just being cancelled does not wait for it.
        self.queue.cancel_meeting(id)?;
        self.writer.cancel(id)?;
        let mut live = self.live.lock().unwrap_or_else(PoisonError::into_inner);
        live.last.take_if(|t| copy(t).meeting_id == id);
        drop(live);
        remove()?;
        // What was read of it must not get into an answer.
        self.writer.read_again();
        self.tell_conversations();
        Ok(())
    }

    /// Any of them may have lost something with a meeting, or got it back.
    fn tell_conversations(&self) {
        for conversation in self.store.conversations().unwrap_or_default() {
            (self.events)(Event::AssistantChanged(conversation.id));
        }
    }
}

fn copy(text: &Arc<Mutex<LiveTranscript>>) -> LiveTranscript {
    text.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

impl Preview {
    fn words(&self) -> Option<LiveWords> {
        let running = self.running.as_ref().map(Live::text);
        Some(LiveWords {
            running: running.is_some(),
            words: running.or_else(|| self.last.as_ref().map(copy))?,
        })
    }
}

impl Engine {
    /// Recovers interrupted work, then starts the background queue.
    pub fn start(store: Store, providers: Arc<dyn Providers>, events: Events) -> Result<Self> {
        let providers: Arc<dyn Providers> = Arc::new(WithServices {
            inner: providers,
            store: store.clone(),
        });
        let queue = Queue::new(store.clone(), providers.clone(), events.clone());
        let live: Arc<Mutex<Preview>> = Arc::default();
        let seen = live.clone();
        let writer = Writer::new(
            store.clone(),
            providers.clone(),
            events.clone(),
            queue.clone(),
            Arc::new(move || seen.lock().unwrap_or_else(PoisonError::into_inner).words()),
        );
        let (tidier, tell) = (writer.clone(), events.clone());
        let dictations = Dictations::new(
            store.clone(),
            providers.clone(),
            Arc::new(move |event| {
                if matches!(event, Event::Dictation(DictationEvent::ModelReady)) {
                    tidier.prepare_tidying();
                }
                tell(event);
            }),
            queue.clone(),
        );
        let engine = Self {
            store,
            events,
            queue,
            writer,
            dictations,
            session: Arc::default(),
            changing: Arc::default(),
            providers,
            live,
            applying: Arc::default(),
            binning: Arc::default(),
            retention: Arc::default(),
        };
        engine.recover()?;
        engine.queue.spawn();
        engine.writer.spawn();
        *engine
            .retention
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(retention::spawn(
            engine.store.clone(),
            engine.events.clone(),
            engine.eraser(),
        ));
        Ok(engine)
    }

    // Recording

    pub fn start_recording(
        &self,
        title: &str,
        sources: &[TrackSource],
        language: Option<String>,
    ) -> Result<RecordingStatus> {
        self.record(Subject::New { title, language }, sources)
    }

    /// Records a finished meeting further. The new part belongs to the same
    /// meeting and goes on where it ended; its words are added to the
    /// transcript when the recording stops. Not for a meeting that is being
    /// transcribed, is in the Trash or came from a file.
    pub fn record_more(
        &self,
        meeting_id: &str,
        sources: &[TrackSource],
    ) -> Result<RecordingStatus> {
        self.record(Subject::Further(meeting_id), sources)
    }

    fn record(&self, subject: Subject, sources: &[TrackSource]) -> Result<RecordingStatus> {
        let _changing = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut slot = self.session();
        if slot.is_some() {
            return Err(AppError::new(
                ErrorCode::InvalidState,
                "A recording is already in progress.",
            ));
        }
        let language = match &subject {
            Subject::New { language, .. } => language.clone(),
            Subject::Further(id) => {
                // Asked before a microphone is opened for nothing.
                self.store.can_record_more(id)?;
                self.store.meeting(id)?.language
            }
        };
        let ended = {
            let engine = self.clone();
            // The monitor calls this when recording can't continue.
            Arc::new(move |reason: AppError| {
                engine.emit(Event::Notice(reason));
                match engine.finish_recording(false) {
                    // The user stopped it at the same moment.
                    Err(e) if e.code == ErrorCode::InvalidState => {}
                    Err(e) => engine.emit(Event::Notice(e)),
                    Ok(_) => {}
                }
            })
        };
        let settings = self.store.settings()?;
        let wanted = settings.live_transcript && live::supported();
        self.queue.set_recording(true);
        let mut started = None;
        let session = Session::start(
            &self.store,
            subject,
            sources,
            self.events.clone(),
            ended,
            |id, tracks| {
                if !wanted {
                    return tracks.into_iter().map(|t| t.1).collect();
                }
                let room = self.queue.reserve_for_live();
                let (live, writers) = Live::start(
                    id,
                    language,
                    tracks,
                    self.providers.clone(),
                    settings,
                    self.events.clone(),
                    room,
                );
                // What is heard is saved as it comes, so that it is there
                // when the recording stops, whatever happens afterwards.
                live.keep_in(self.store.clone());
                started = Some(live);
                writers
            },
        );
        let session = match session {
            Ok(session) => session,
            Err(e) => {
                started.map(Live::stop);
                self.queue.set_recording(false);
                return Err(e);
            }
        };
        let status = session.status();
        *slot = Some(session);
        *self.preview() = Preview {
            running: started,
            last: None,
        };
        drop(slot);
        self.emit(Event::MeetingsChanged);
        Ok(status)
    }

    pub fn pause_recording(&self) -> Result<RecordingStatus> {
        self.with_session(Session::pause)
    }

    pub fn resume_recording(&self) -> Result<RecordingStatus> {
        self.with_session(Session::resume)
    }

    /// Mutes or unmutes the microphones of the recording. See
    /// [`Session::set_muted`].
    pub fn mute_recording(&self, muted: bool) -> Result<RecordingStatus> {
        self.with_session(|session| session.set_muted(muted))
    }

    pub fn recording_status(&self) -> Option<RecordingStatus> {
        self.session().as_ref().map(Session::status)
    }

    /// Applies to the live words at once, and to the whole final transcript.
    pub fn set_recording_language(&self, language: Option<String>) -> Result<RecordingStatus> {
        let status = {
            let mut slot = self.session();
            let session = slot.as_mut().ok_or_else(not_recording)?;
            if session.status().language == language {
                return Ok(session.status());
            }
            session.set_language(&self.store, language.clone())?;
            session.status()
        };
        if let Some(live) = &self.preview().running {
            live.set_language(language);
        }
        self.emit(Event::MeetingsChanged);
        Ok(status)
    }

    /// Continues the running or paused recording with other microphones. If
    /// one cannot be opened, the current ones keep recording.
    pub fn set_recording_sources(&self, sources: &[TrackSource]) -> Result<RecordingStatus> {
        // Keeps the recording from stopping meanwhile. The session itself
        // stays free, so status and pausing never wait for a slow microphone.
        let _changing = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        let microphones = self
            .session()
            .as_ref()
            .map(Session::microphones)
            .ok_or_else(not_recording)?;
        microphones.switch(&self.store, sources, |tracks| {
            match &self.preview().running {
                Some(live) => live.replace_tracks(tracks),
                None => tracks.into_iter().map(|t| t.1).collect(),
            }
        })?;
        self.emit(Event::MeetingsChanged);
        self.recording_status().ok_or_else(not_recording)
    }

    pub fn rename_recording(&self, title: &str) {
        if let Some(s) = self.session().as_mut() {
            s.rename(title);
        }
    }

    /// Finalises the audio and queues it for transcription.
    pub fn stop_recording(&self) -> Result<Meeting> {
        self.finish_recording(true)
    }

    fn finish_recording(&self, report_fault: bool) -> Result<Meeting> {
        let _changing = self.ready_to_stop()?;
        let session = self.session().take().ok_or_else(not_recording)?;
        let id = session.meeting_id().to_owned();
        let further = session.is_further();
        let stopped = session.stop(&self.store);
        let running = self.preview().running.take();
        let ending = running.and_then(|live| {
            if live.keeps_words() && stopped.as_ref().is_ok_and(|s| s.has_audio) {
                self.preview().last = Some(live.shown());
                // The last words are saved when they have come.
                live.save();
                // Keeps the job waiting until its words are all there.
                return Some((live, self.queue.reserve_for_live()));
            }
            // Frees the model before the full pass needs it.
            let text = live.stop();
            self.preview().last = Some(Arc::new(Mutex::new(text)));
            None
        });
        self.queue.set_recording(false);
        self.emit(Event::Recording(None));
        // Whatever was captured is kept and transcribed, even after a fault.
        let queued = stopped.and_then(|stopped| {
            if let Some(fault) = stopped.fault.filter(|_| report_fault) {
                self.emit(Event::Notice(fault));
            }
            if stopped.has_audio {
                let job = self.enqueue(&id)?;
                if let Some((live, room)) = ending {
                    self.keep_words(job.id, live, room);
                }
                Ok(())
            } else if further {
                self.store.drop_part(&id)?;
                Err(AppError::new(
                    ErrorCode::InvalidInput,
                    "No audio was captured, so the meeting is as it was.",
                )
                .with_action("Check the microphone and its input level, then record again."))
            } else {
                self.store.set_meeting_status(&id, MeetingStatus::Failed)?;
                Err(AppError::new(
                    ErrorCode::InvalidInput,
                    "No audio was captured in this recording.",
                )
                .with_action("Check the microphone and its input level, then record again."))
            }
        });
        self.emit(Event::MeetingsChanged);
        queued?;
        self.store.meeting(&id)
    }

    /// The live preview, during a recording and afterwards until the full
    /// transcript is ready: also after another recording has begun, after the
    /// app was opened again, and when the transcript was never written.
    pub fn live_transcript(&self, meeting_id: &str) -> Option<LiveTranscript> {
        let shown = self.shown_words(meeting_id);
        shown.or_else(|| self.saved_words(meeting_id))
    }

    /// The words heard while recording, from the database.
    fn saved_words(&self, meeting_id: &str) -> Option<LiveTranscript> {
        let lines = self.store.live_words(meeting_id).unwrap_or_else(|e| {
            log::warn!("saved live words could not be read: {:?}", e.code);
            vec![]
        });
        (!lines.is_empty()).then(|| LiveTranscript {
            meeting_id: meeting_id.to_owned(),
            state: LiveState::Off,
            message: None,
            lines,
        })
    }

    /// What is in memory: the running preview, or the last one.
    fn shown_words(&self, meeting_id: &str) -> Option<LiveTranscript> {
        let mut preview = self.preview();
        if let Some(live) = &preview.running {
            let text = live.text();
            if text.meeting_id == meeting_id {
                return Some(text);
            }
        }
        let last = copy(preview.last.as_ref()?);
        let shown = last.meeting_id.clone();
        // The words of a further part are shown until they are in the
        // transcript, which the meeting had before.
        let written = |m: Meeting| {
            m.speech_model.is_some() && !self.store.has_unwritten_part(&m.id).unwrap_or(false)
        };
        let done = self.store.meeting(&shown).map_or(true, written);
        if done {
            preview.last = None;
        }
        (!done && shown == meeting_id).then_some(last)
    }

    /// Waits for the last words, apart from whoever stopped the recording, and
    /// leaves them for the job. Without them it hears the recording itself.
    fn keep_words(&self, job: String, live: Live, room: impl Send + 'static) {
        let store = self.store.clone();
        let wait = move || {
            let lines = live.finish();
            if let Err(e) = kept::save(&store, &job, &lines) {
                log::warn!("live words could not be kept: {:?}", e.code);
            }
            drop(room);
        };
        let thread = std::thread::Builder::new().name("last-words".into());
        if thread.spawn(wait).is_err() {
            log::warn!("the last words were not waited for");
        }
    }

    /// Fails instead of waiting when someone else is already stopping: they
    /// may be waiting for this very thread.
    fn ready_to_stop(&self) -> Result<MutexGuard<'_, ()>> {
        loop {
            match self.changing.try_lock() {
                Ok(guard) => return Ok(guard),
                Err(TryLockError::Poisoned(e)) => return Ok(e.into_inner()),
                Err(TryLockError::WouldBlock) if self.session().is_none() => {
                    return Err(not_recording())
                }
                Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(10)),
            }
        }
    }

    // Dictation

    /// Opens the microphone, then gets the model ready. Returns at once; the
    /// rest is told by [`Event::Dictation`]. Fails without opening anything
    /// when there is no speech model. It has nothing to do with a recording
    /// that runs, and leaves it alone.
    ///
    /// Without `live_words`, or with too little memory for them, no words are
    /// sent while speaking.
    /// `changes_text` if what is said is what to do with a selected text.
    pub fn start_dictation(&self, live_words: bool, changes_text: bool) -> Result<()> {
        let shows = live_words && live::supported();
        self.dictations.start_for(shows, changes_text)
    }

    /// The jobs, each waiting one with what it waits for besides its turn.
    pub fn jobs(&self) -> Result<Vec<Job>> {
        self.queue.jobs()
    }

    /// Reads what is left and returns all of it, corrected or in a style if
    /// the person wants that and it does not take too long. `app` is the
    /// bundle id of the app it is for, which may have a style of its own.
    /// Blocks; at most 30 s for the words and 20 s for that. Also returns the
    /// words of a dictation that ended by itself, once.
    pub fn finish_dictation(&self, app: Option<&str>) -> Result<Dictated> {
        let mark = self.writer.tidying_mark();
        let heard = self.dictations.finish()?;
        (self.events)(Event::Dictation(DictationEvent::AllHeard));
        Ok(self.written(&heard, app, mark))
    }

    /// The same for words that a test has instead of a microphone.
    pub fn written_as_heard(&self, heard: &str, app: Option<&str>) -> Dictated {
        self.written(heard, app, self.writer.tidying_mark())
    }

    fn written(&self, heard: &str, app: Option<&str>, mark: u64) -> Dictated {
        let settings = self.store.settings().unwrap_or_default();
        let prepared = prepared(heard, &settings);
        let wish = settings.writing.clone().for_app(app);
        let wish = wish.with_memory(&settings.writing_memory);
        let improved = prepared
            .to_improve()
            .and_then(|text| self.writer.tidy(text, &wish, mark));
        prepared.finished(improved).shown_in(app)
    }

    /// Into the history, if the person wants one. A failure is no reason to
    /// disturb them: the text itself has arrived.
    pub fn keep_dictation(&self, dictated: &Dictated, app: Option<&str>) {
        let wanted = self.store.settings().is_ok_and(|s| s.dictation_history);
        if !wanted || dictated.text.trim().is_empty() {
            return;
        }
        let now = retention::now_ms();
        let kept = self
            .store
            .add_dictation(&dictated.text, &dictated.spoken, app, now);
        if let Err(e) = kept {
            log::warn!("a dictation could not be kept: {:?}", e.code);
        }
    }

    /// The newest dictation of the history as it was typed, for pasting it
    /// again when the one in memory is gone. None without a history: an entry
    /// left from before it was turned off is not the last thing said.
    pub fn last_dictation(&self) -> Option<zeroize::Zeroizing<String>> {
        let wanted = self.store.settings().is_ok_and(|s| s.dictation_history);
        let last = wanted.then(|| self.store.last_dictation()).transpose();
        match last {
            Ok(last) => last.flatten().map(|d| zeroize::Zeroizing::new(d.text)),
            Err(e) => {
                log::warn!("the last dictation could not be read: {:?}", e.code);
                None
            }
        }
    }

    /// Whether a selected text could be changed by voice now, so that nobody
    /// speaks in vain.
    pub fn can_change_text(&self) -> Result<()> {
        self.writer.can_change_text()
    }

    /// What was said is what to do with `selected`. Returns the new text.
    /// Blocks like [`Self::finish_dictation`].
    pub fn finish_change(&self, selected: &str) -> Result<zeroize::Zeroizing<String>> {
        let mark = self.writer.tidying_mark();
        let request = self.dictations.finish()?;
        if !request.chars().any(char::is_alphanumeric) {
            return Err(AppError::new(ErrorCode::InvalidInput, "Nothing was said.")
                .with_action("Select the text again, then say how it should change."));
        }
        self.writer.change(selected, &request, mark)
    }

    /// Who would write a new version of a selected text now, or why nobody
    /// can.
    pub fn reviser(&self) -> Result<RewriteModel> {
        self.writer.reviser()
    }

    /// A new version of `selected`, as its card asks. Blocks, for at most a
    /// minute and a half; [`Self::cancel_revision`] ends it at once.
    pub fn revise(
        &self,
        selected: &str,
        request: &RewriteRequest,
    ) -> Result<zeroize::Zeroizing<String>> {
        let mark = self.writer.tidying_mark();
        self.writer.revise(selected, request, mark)
    }

    pub fn cancel_revision(&self) {
        self.writer.cancel_tidying();
    }

    /// Forgets everything. No event of this dictation follows.
    pub fn cancel_dictation(&self) {
        self.dictations.cancel();
        self.writer.cancel_tidying();
    }

    /// Whether one is listening or reading. False once it ended by itself.
    pub fn is_dictating(&self) -> bool {
        self.dictations.is_running()
    }

    // Import and queue

    pub fn import(
        &self,
        path: &Path,
        language: Option<String>,
        separate_channels: bool,
    ) -> Result<Meeting> {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|_| path.is_file())
            .ok_or_else(|| {
                AppError::new(ErrorCode::NotFound, "The selected file could not be found.")
            })?;
        let title = Path::new(name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(name);
        let settings = self.store.settings()?;
        let (meeting, _) = self.store.create_meeting(
            NewMeeting {
                title: title.to_owned(),
                origin: MeetingOrigin::Imported,
                source_name: Some(name.to_owned()),
                language,
                expected_speakers: None,
            },
            settings.recovery,
            &[],
        )?;
        let source = ImportSource {
            path: path.to_string_lossy().into_owned(),
            separate_channels,
        };
        let source = serde_json::to_vec(&source)
            .map_err(|_| AppError::internal("The import could not be saved."))?;
        self.queue_import(&meeting.id, |job| {
            self.store.save_checkpoint(job, "import", "source", &source)
        })?;
        self.emit(Event::MeetingsChanged);
        self.store.meeting(&meeting.id)
    }

    /// A meeting whose file could not be noted has nothing to read: it would
    /// be worked on in vain and stay behind empty, so it goes again.
    fn queue_import(&self, id: &str, note: impl FnOnce(&str) -> Result<()>) -> Result<()> {
        let Err(e) = self.queue.enqueue_with(id, note) else {
            return Ok(());
        };
        if let Err(left) = self.eraser().erase(id) {
            log::warn!("a file that was not added left a meeting: {:?}", left.code);
        }
        Err(e)
    }

    /// Also used to transcribe a finished meeting again with other models.
    pub fn enqueue(&self, meeting_id: &str) -> Result<Job> {
        if !self.store.audio_available(meeting_id)? {
            return Err(audio_gone());
        }
        // Writing it all again would lose the words of the parts whose audio
        // is gone. Only a part that is not written yet can still be.
        let whole = self.store.audio_is_whole(meeting_id)?;
        if !whole && !self.store.has_unwritten_part(meeting_id)? {
            return Err(AppError::new(
                ErrorCode::AudioDisposed,
                "The audio of an earlier part of this meeting is no longer available, so it cannot be transcribed again.",
            ));
        }
        self.queue.enqueue_with(meeting_id, |_| Ok(()))
    }

    pub fn retry(&self, job_id: &str) -> Result<()> {
        self.queue.retry(job_id)
    }

    pub fn cancel(&self, job_id: &str) -> Result<()> {
        self.queue.cancel(job_id)
    }

    // Summaries

    pub fn summary(&self, meeting_id: &str) -> Result<MeetingSummary> {
        self.writer.summary(meeting_id)
    }

    /// Queues the summary, also to write it again.
    pub fn summarise(&self, meeting_id: &str) -> Result<()> {
        self.writer.ask(meeting_id)
    }

    /// Loads an installed summary model once and then calls `choose`, which
    /// saves the choice. While a recording or a transcription needs the memory
    /// it is chosen without being loaded.
    pub fn try_summary_model(&self, id: &str, choose: impl FnOnce() -> Result<()>) -> Result<()> {
        self.writer.try_model(id, choose)
    }

    pub fn cancel_summary(&self, meeting_id: &str) -> Result<()> {
        self.writer.cancel(meeting_id)
    }

    pub fn summary_backlog(&self) -> Result<SummaryBacklog> {
        self.writer.backlog()
    }

    /// Queues every meeting that never had a summary, behind all others.
    pub fn summarise_all(&self) -> Result<()> {
        self.writer.ask_all()
    }

    pub fn cancel_summarise_all(&self) -> Result<()> {
        self.writer.cancel_all()
    }

    // Meetings

    fn eraser(&self) -> Eraser {
        Eraser {
            store: self.store.clone(),
            events: self.events.clone(),
            queue: self.queue.clone(),
            writer: self.writer.clone(),
            live: self.live.clone(),
            binning: self.binning.clone(),
        }
    }

    /// Applies the retention periods as if it were this time.
    pub fn sweep(&self, now_ms: i64) -> Result<bool> {
        retention::sweep(&self.store, now_ms, &|id| self.eraser().erase(id))
    }

    /// Empties the Trash of what is due, as if it were this moment.
    pub fn sweep_trash(&self, now: &Moment) -> Result<bool> {
        retention::sweep_trash(&self.store, now, &self.eraser())
    }

    /// Deletes a meeting for good, without the Trash.
    pub fn delete_meeting(&self, id: &str) -> Result<()> {
        self.check_not_recorded(id)?;
        self.eraser().erase(id)?;
        self.meetings_changed();
        Ok(())
    }

    /// What a person deletes. It can be restored for 30 days.
    pub fn trash_meeting(&self, id: &str) -> Result<()> {
        self.check_not_recorded(id)?;
        self.eraser().trash(id)?;
        self.meetings_changed();
        Ok(())
    }

    pub fn restore_meeting(&self, id: &str) -> Result<Meeting> {
        let eraser = self.eraser();
        let restored = {
            let _binning = eraser.binning();
            self.store.restore_meeting(id)?
        };
        eraser.tell_conversations();
        self.meetings_changed();
        Ok(restored)
    }

    /// Deletes these for good, if they are in the Trash. One that cannot go
    /// does not keep the others.
    pub fn delete_trashed(&self, ids: &[String]) -> Result<()> {
        let eraser = self.eraser();
        let mut failure = None;
        for id in ids {
            match eraser.erase_trashed(id) {
                Err(e) if e.code != ErrorCode::NotFound => failure = Some(e),
                _ => {}
            }
        }
        self.meetings_changed();
        failure.map_or(Ok(()), Err)
    }

    /// Removes the meeting of a file that was just added, so that the file can
    /// be added in another way. Returns false when its transcription is no
    /// longer waiting.
    pub fn take_back_import(&self, id: &str) -> Result<bool> {
        let imported = self.store.meeting(id)?.origin == MeetingOrigin::Imported;
        let jobs = self.store.jobs()?;
        let waits = |j: &Job| j.meeting_id == id && j.state == JobState::Queued;
        if !imported || !jobs.iter().any(waits) {
            return Ok(false);
        }
        self.delete_meeting(id)?;
        Ok(true)
    }

    fn check_not_recorded(&self, id: &str) -> Result<()> {
        let recorded = self
            .session()
            .as_ref()
            .is_some_and(|s| s.meeting_id() == id);
        if recorded {
            return Err(AppError::new(
                ErrorCode::InvalidState,
                "Stop the recording before deleting it.",
            ));
        }
        Ok(())
    }

    fn meetings_changed(&self) {
        self.emit(Event::MeetingsChanged);
        self.emit(Event::JobsChanged);
        self.emit(Event::SummariesChanged);
    }

    /// The reviewer is done. Applies the retention policy.
    pub fn finish_review(&self, id: &str) -> Result<Meeting> {
        let meeting = self.store.meeting(id)?;
        if !matches!(
            meeting.status,
            MeetingStatus::Ready | MeetingStatus::NeedsReview
        ) {
            return Err(AppError::new(
                ErrorCode::InvalidState,
                "This meeting is not waiting for review.",
            ));
        }
        self.store
            .set_meeting_status(id, MeetingStatus::Completed)?;
        let disposed = match self.store.settings()?.retention {
            RetentionPolicy::AfterReview | RetentionPolicy::AfterTranscription => {
                retention::dispose(&self.store, id)
            }
            _ => Ok(()),
        };
        self.emit(Event::MeetingsChanged);
        disposed?;
        self.store.meeting(id)
    }

    /// To be called when a person changed what an online model may do.
    pub fn online_changed(&self) {
        self.writer.online_changed();
        self.prepare_voice();
    }

    /// Has the online voice wait, started, if it is chosen and may be used.
    /// Returns at once.
    pub fn prepare_voice(&self) {
        let settings = self.store.settings().unwrap_or_default();
        let wanted = crate::voice::keeps_live_words(&settings);
        self.providers.keep_voice_ready(wanted);
    }

    pub fn settings_changed(&self) {
        self.writer.settings_changed();
        self.prepare_voice();
    }

    /// How far the index for searching by meaning is, and what it takes.
    pub fn search_index(&self) -> Result<SearchIndex> {
        self.writer.search_index()
    }

    /// Deletes the index and turns searching by meaning off.
    pub fn clear_search_index(&self) -> Result<()> {
        self.writer.clear_search_index()
    }

    /// Quitting now would lose a recording for good, because its key is only
    /// in memory.
    pub fn quitting_loses_audio(&self) -> bool {
        self.store.lost_on_exit().map_or(true, |n| n > 0)
    }

    /// Whether a recording is running, starting or stopping. Never waits.
    pub fn is_recording(&self) -> bool {
        let changing = matches!(self.changing.try_lock(), Err(TryLockError::WouldBlock));
        changing || self.session.try_lock().map_or(true, |s| s.is_some())
    }

    pub fn is_busy(&self) -> bool {
        self.is_recording() || self.queue.is_running() || self.writer.is_writing()
    }

    /// Safe shutdown: finishes the recording and stops workers. Unfinished
    /// jobs resume at next launch.
    pub fn shutdown(&self) {
        if self.session().is_some() {
            let _ = self.stop_recording();
        }
        // One that was already stopping still has audio to save.
        drop(self.changing.lock());
        self.dictations.shutdown();
        self.queue.shutdown();
        self.providers.keep_voice_ready(false);
        *self
            .retention
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = None;
    }

    fn recover(&self) -> Result<()> {
        let interrupted = self.store.list_meetings(&MeetingQuery {
            statuses: vec![MeetingStatus::Recording],
            ..Default::default()
        })?;
        for m in interrupted {
            let id = &m.meeting.id;
            let recovered = self.store.recover_audio(id);
            if let Err(e) = &recovered {
                if e.code == ErrorCode::StorageUnavailable {
                    // Still marked as recording, so the next launch tries again.
                    self.emit(Event::Notice(
                        AppError::new(
                            ErrorCode::StorageUnavailable,
                            "An interrupted recording is on a drive that is not connected.",
                        )
                        .with_action(
                            "Connect the drive, then quit and reopen Meeting Desk to recover it.",
                        ),
                    ));
                    continue;
                }
            }
            // A meeting that was recorded further has its transcript, and is
            // left as it was when nothing new can be written.
            let further = self.store.has_unwritten_part(id)?;
            let saved = recovered.as_ref().is_ok_and(|r| r.blocks > 0);
            if further && !saved {
                self.store.drop_part(id)?;
            } else {
                self.store
                    .set_meeting_status(id, MeetingStatus::Interrupted)?;
            }
            let notice = match recovered {
                Ok(r) if r.blocks > 0 => {
                    self.queue.enqueue_with(id, |_| Ok(()))?;
                    format!(
                        "A recording was interrupted. {} of audio was recovered and queued for transcription.",
                        plain_duration(r.duration_ms)
                    )
                }
                Ok(_) if further => "A recording was interrupted before any audio of the new part was saved. The meeting is as it was.".to_owned(),
                Ok(_) => "A recording was interrupted before any audio was saved.".to_owned(),
                Err(e) => format!(
                    "A recording was interrupted and its audio could not be recovered. {}",
                    e.message
                ),
            };
            self.emit(Event::Notice(AppError::new(
                ErrorCode::InvalidState,
                notice,
            )));
        }
        self.queue.resume_interrupted()
    }

    fn with_session(&self, f: impl FnOnce(&mut Session) -> Result<()>) -> Result<RecordingStatus> {
        let mut slot = self.session();
        let session = slot.as_mut().ok_or_else(not_recording)?;
        f(session)?;
        Ok(session.status())
    }

    fn preview(&self) -> MutexGuard<'_, Preview> {
        self.live.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn session(&self) -> MutexGuard<'_, Option<Session>> {
        // A panic elsewhere must not make a live recording unreachable.
        self.session.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn emit(&self, event: Event) {
        (self.events)(event)
    }
}

fn not_recording() -> AppError {
    AppError::new(
        ErrorCode::InvalidState,
        "There is no recording in progress.",
    )
}

pub(crate) fn audio_gone() -> AppError {
    AppError::new(
        ErrorCode::AudioDisposed,
        "The audio for this meeting is no longer available.",
    )
}

fn plain_duration(ms: i64) -> String {
    match ms / 60_000 {
        0 => format!("{} seconds", ms / 1000),
        1 => "1 minute".into(),
        m => format!("{m} minutes"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use md_store::MemorySecretStore;

    struct NoModels;

    impl Providers for NoModels {
        fn speech(&self, _: &str, _: bool) -> Result<Box<dyn SpeechToTextProvider>> {
            Err(AppError::internal("none"))
        }
        fn diarizer(&self, _: &str) -> Result<Box<dyn SpeakerDiarizationProvider>> {
            Err(AppError::internal("none"))
        }
        fn embedder(&self, _: &str) -> Result<Box<dyn SpeakerEmbeddingProvider>> {
            Err(AppError::internal("none"))
        }
        fn vad(&self) -> Result<Box<dyn VoiceActivityProvider>> {
            Err(AppError::internal("none"))
        }
    }

    #[test]
    fn a_file_that_cannot_be_noted_leaves_no_meeting_and_no_job() {
        let dir = tempfile::tempdir().unwrap();
        let secrets = Arc::new(MemorySecretStore::new());
        let store = Store::open(&dir.path().join("data"), secrets).unwrap();
        let engine = Engine::start(store.clone(), Arc::new(NoModels), Arc::new(|_| {})).unwrap();
        let new = NewMeeting {
            title: "Call".into(),
            origin: MeetingOrigin::Imported,
            source_name: Some("call.wav".into()),
            language: None,
            expected_speakers: None,
        };
        let (meeting, _) = store
            .create_meeting(new, RecoveryPolicy::Recoverable, &[])
            .unwrap();
        // Stands for a disk that takes no more.
        let full = |_: &str| Err(AppError::internal("The import could not be saved."));
        assert!(engine.queue_import(&meeting.id, full).is_err());
        assert!(store.jobs().unwrap().is_empty());
        assert_eq!(
            store.meeting(&meeting.id).unwrap_err().code,
            ErrorCode::NotFound
        );
        engine.shutdown();
    }
}
