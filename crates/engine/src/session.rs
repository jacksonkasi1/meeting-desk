//! One live recording: capture into encrypted blocks, watched by a monitor
//! that reports status and ends the recording if it can't continue safely.

use crate::later::later;
use crate::live::Track;
use crate::speakers::Side;
use crate::{Event, Events};
use md_audio::{Capture, CaptureTrack};
use md_store::{NewMeeting, NewTrack, Store};
use md_types::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

/// Refuse to start below this, about 4 hours on one track plus working room.
const START_BYTES: u64 = 1 << 30;
const WARN_BYTES: u64 = 1 << 30;
/// Stop while there is still room to finalise and save the transcript.
const STOP_BYTES: u64 = 300 << 20;
const STATUS_EVERY: Duration = Duration::from_millis(100);

pub struct Session {
    shared: Arc<Shared>,
    monitor: Option<JoinHandle<()>>,
    further: bool,
}

pub struct Stopped {
    pub has_audio: bool,
    pub fault: Option<AppError>,
}

/// What a recording is of.
pub enum Subject<'a> {
    New {
        title: &'a str,
        language: Option<String>,
    },
    /// A further part of this finished meeting.
    Further(&'a str),
}

struct Shared {
    meeting_id: String,
    title: Mutex<String>,
    language: Mutex<Option<String>>,
    sources: Mutex<Vec<TrackSource>>,
    capture: Capture,
    /// Where this recording begins in its meeting. Not zero for a further
    /// part, whose time goes on where the part before ended.
    starts_at_ms: i64,
    phase: Mutex<RecordingPhase>,
    free_bytes: std::sync::atomic::AtomicU64,
    done: AtomicBool,
}

impl Session {
    pub fn start(
        store: &Store,
        subject: Subject,
        sources: &[TrackSource],
        events: Events,
        ended: Arc<dyn Fn(AppError) + Send + Sync>,
        listen: impl FnOnce(&str, Vec<Track>) -> Vec<Box<dyn BlockWriter>>,
    ) -> Result<Self> {
        if !store.storage_available() {
            return Err(AppError::new(
                ErrorCode::StorageUnavailable,
                "The storage location is not available.",
            )
            .with_action("Reconnect the drive, or choose another location in Settings."));
        }
        let free = store.free_bytes()?;
        if free < START_BYTES {
            return Err(AppError::new(
                ErrorCode::DiskFull,
                "There is not enough free space to record safely.",
            )
            .with_action("Free at least 1 GB, or choose another storage location in Settings."));
        }
        let (capture, sources) = open(sources)?;
        let tracks = new_tracks(&capture.tracks());
        let recovery = store.settings()?.recovery;
        let further = matches!(subject, Subject::Further(_));
        let (id, title, language, tracks, starts_at_ms) = match subject {
            Subject::New { title, language } => {
                let title = Some(title.trim())
                    .filter(|t| !t.is_empty())
                    .unwrap_or("Untitled meeting")
                    .to_owned();
                let new = NewMeeting {
                    title: title.clone(),
                    origin: MeetingOrigin::Recorded,
                    source_name: None,
                    language: language.clone(),
                    expected_speakers: None,
                };
                let (meeting, tracks) = store.create_meeting(new, recovery, &tracks)?;
                (meeting.id, title, language, tracks, 0)
            }
            Subject::Further(id) => {
                let part = store.begin_part(id, recovery, &tracks)?;
                let meeting = store.meeting(id)?;
                let starts_at_ms = part.starts_at_ms;
                (
                    meeting.id,
                    meeting.title,
                    meeting.language,
                    part.tracks,
                    starts_at_ms,
                )
            }
        };
        let started = store.check_encryption(&id).and_then(|()| {
            let writers = tracks
                .iter()
                .map(|t| Ok((Side::of(t), store.block_writer(&id, &t.id)?)))
                .collect::<Result<Vec<_>>>()?;
            store.set_meeting_status(&id, MeetingStatus::Recording)?;
            capture.start(later(listen(&id, writers), starts_at_ms))
        });
        if let Err(e) = started {
            // Nothing was recorded, so leave no empty meeting behind, and a
            // meeting that was to go on as it was.
            let _ = match further {
                true => store.drop_part(&id).map(|_| ()),
                false => store.delete_meeting(&id),
            };
            return Err(e);
        }
        let shared = Arc::new(Shared {
            meeting_id: id,
            title: Mutex::new(title),
            language: Mutex::new(language),
            sources: Mutex::new(sources),
            capture,
            starts_at_ms,
            phase: Mutex::new(RecordingPhase::Recording),
            free_bytes: free.into(),
            done: AtomicBool::new(false),
        });
        let monitor = {
            let (shared, store) = (shared.clone(), store.clone());
            std::thread::Builder::new()
                .name("recording-monitor".into())
                .spawn(move || shared.watch(&store, &events, &*ended))
                .map_err(|_| AppError::internal("Recording could not be supervised."))?
        };
        Ok(Self {
            shared,
            monitor: Some(monitor),
            further,
        })
    }

    /// Whether this records a further part of a meeting that was finished.
    pub fn is_further(&self) -> bool {
        self.further
    }

    pub fn meeting_id(&self) -> &str {
        &self.shared.meeting_id
    }

    pub fn status(&self) -> RecordingStatus {
        self.shared.status()
    }

    pub fn set_language(&mut self, store: &Store, language: Option<String>) -> Result<()> {
        store.set_meeting_language(&self.shared.meeting_id, language.as_deref())?;
        *lock(&self.shared.language) = language;
        Ok(())
    }

    /// For changing microphones without holding up the rest of the session
    /// while a slow one opens.
    pub fn microphones(&self) -> Microphones {
        Microphones(self.shared.clone())
    }

    pub fn rename(&mut self, title: &str) {
        *lock(&self.shared.title) = title.to_owned();
    }

    pub fn pause(&mut self) -> Result<()> {
        self.shared.capture.pause();
        *lock(&self.shared.phase) = RecordingPhase::Paused;
        Ok(())
    }

    pub fn resume(&mut self) -> Result<()> {
        self.shared.capture.resume();
        *lock(&self.shared.phase) = RecordingPhase::Recording;
        Ok(())
    }

    /// Records silence in place of the microphones, or their sound again.
    /// What the Mac plays is recorded either way. Nothing of the voice is
    /// kept meanwhile, and the live words hear silence too.
    pub fn set_muted(&mut self, muted: bool) -> Result<()> {
        self.shared.capture.set_muted(muted);
        Ok(())
    }

    /// Keeps everything captured, even after a fault.
    pub fn stop(mut self, store: &Store) -> Result<Stopped> {
        *lock(&self.shared.phase) = RecordingPhase::Stopping;
        self.shared.done.store(true, Ordering::Release);
        if let Some(monitor) = self.monitor.take() {
            // The monitor itself may be the caller, after a fault.
            if monitor.thread().id() != std::thread::current().id() {
                let _ = monitor.join();
            }
        }
        let id = &self.shared.meeting_id;
        let report = self.shared.capture.stop();
        // Blocks already written stay valid even if the last one failed.
        let duration = self.shared.starts_at_ms
            + match &report {
                Ok(r) => r.duration_ms,
                Err(_) => self.shared.capture.elapsed_ms(),
            };
        let detail = report.as_ref().ok().map(|r| {
            format!(
                "duration_ms={} dropped_frames={} gaps={} drift_ppm={:?}",
                r.duration_ms, r.dropped_frames, r.gaps, r.drift_ppm
            )
        });
        let unsaved = close(store, id, duration, detail.as_deref())?;
        Ok(Stopped {
            has_audio: self.shared.capture.blocks_written() > 0,
            // Reported even when it happens while saving the last block.
            fault: self.shared.capture.fault().or(unsaved),
        })
    }
}

/// Saves how a recording ended. The audio is closed whatever else could not be
/// saved, or the meeting would stay a recording until the next launch. Returns
/// what went wrong with the rest.
fn close(
    store: &Store,
    id: &str,
    duration_ms: i64,
    detail: Option<&str>,
) -> Result<Option<AppError>> {
    let length = store.set_meeting_duration(id, duration_ms);
    store.finish_audio(id)?;
    let noted = detail.map_or(Ok(()), |d| store.audit("recording_finished", Some(id), d));
    Ok(length.and(noted).err())
}

/// The microphones of a running recording.
pub struct Microphones(Arc<Shared>);

impl Microphones {
    /// Carries on in the same meeting with other microphones, each on a new
    /// track. If one cannot be opened, the current ones keep recording.
    /// `listen` is given the writers as in [`Session::start`].
    pub fn switch(
        &self,
        store: &Store,
        sources: &[TrackSource],
        listen: impl FnOnce(Vec<Track>) -> Vec<Box<dyn BlockWriter>>,
    ) -> Result<()> {
        let Shared {
            meeting_id,
            capture,
            sources: current,
            starts_at_ms,
            ..
        } = &*self.0;
        if *lock(current) == sources {
            return Ok(());
        }
        capture.switch(sources, |tracks| {
            let tracks = store.add_tracks(meeting_id, &new_tracks(tracks))?;
            let writers = tracks
                .iter()
                .map(|t| Ok((Side::of(t), store.block_writer(meeting_id, &t.id)?)))
                .collect::<Result<Vec<_>>>()?;
            Ok(later(listen(writers), *starts_at_ms))
        })?;
        *lock(current) = sources.to_vec();
        Ok(())
    }
}

/// A meeting is never lost because the sound of the Mac could not be opened.
/// The status then lists the microphones alone, and the window says so.
fn open(sources: &[TrackSource]) -> Result<(Capture, Vec<TrackSource>)> {
    let error = match Capture::open(sources) {
        Ok(capture) => return Ok((capture, sources.to_vec())),
        Err(error) => error,
    };
    let microphones: Vec<_> = sources
        .iter()
        .filter(|s| !s.is_computer())
        .cloned()
        .collect();
    if microphones.is_empty() || microphones.len() == sources.len() {
        return Err(error);
    }
    log::warn!("recording without the sound of this Mac: {:?}", error.code);
    Ok((Capture::open(&microphones)?, microphones))
}

fn new_tracks(tracks: &[CaptureTrack]) -> Vec<NewTrack> {
    tracks
        .iter()
        .map(|t| NewTrack {
            label: t.label.clone(),
            participant: t.participant.clone(),
        })
        .collect()
}

impl Shared {
    fn status(&self) -> RecordingStatus {
        let levels = self.capture.levels();
        let free = self.free_bytes.load(Ordering::Relaxed);
        RecordingStatus {
            meeting_id: self.meeting_id.clone(),
            title: lock(&self.title).clone(),
            language: lock(&self.language).clone(),
            sources: lock(&self.sources).clone(),
            phase: *lock(&self.phase),
            muted: self.capture.muted(),
            elapsed_ms: self.starts_at_ms + self.capture.elapsed_ms(),
            warnings: self.warnings(free),
            levels,
            blocks_written: self.capture.blocks_written(),
            free_bytes: free,
        }
    }

    fn warnings(&self, free: u64) -> Vec<String> {
        let mut out = self.capture.warnings();
        if free < WARN_BYTES {
            out.push("Storage is running low. Recording stops safely if it runs out.".into());
        }
        out
    }

    fn watch(&self, store: &Store, events: &Events, ended: &dyn Fn(AppError)) {
        let mut ticks = 0u32;
        while !self.done.load(Ordering::Acquire) {
            if ticks.is_multiple_of(50) {
                if let Ok(free) = store.free_bytes() {
                    self.free_bytes.store(free, Ordering::Relaxed);
                }
            }
            ticks = ticks.wrapping_add(1);
            if let Some(fault) = self.capture.fault() {
                return ended(fault);
            }
            if self.free_bytes.load(Ordering::Relaxed) < STOP_BYTES {
                return ended(
                    AppError::new(
                        ErrorCode::DiskFull,
                        "Recording stopped because the disk is almost full. The audio so far is saved.",
                    )
                    .with_action("Free some space before recording again."),
                );
            }
            events(Event::Recording(Some(self.status())));
            std::thread::sleep(STATUS_EVERY);
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use md_store::MemorySecretStore;

    #[test]
    fn the_audio_is_closed_when_the_length_cannot_be_saved() {
        let dir = tempfile::tempdir().unwrap();
        let secrets = Arc::new(MemorySecretStore::new());
        let store = Store::open(&dir.path().join("data"), secrets).unwrap();
        let track = || NewTrack {
            label: "Mic".into(),
            participant: None,
        };
        let new = NewMeeting {
            title: "Board".into(),
            origin: MeetingOrigin::Recorded,
            source_name: None,
            language: None,
            expected_speakers: None,
        };
        let (meeting, _) = store
            .create_meeting(new, RecoveryPolicy::Recoverable, &[track()])
            .unwrap();
        let id = &meeting.id;
        store
            .set_meeting_status(id, MeetingStatus::Recording)
            .unwrap();
        // A length that the store refuses stands for any failure to save it.
        let unsaved = close(&store, id, -1, Some("duration_ms=-1")).unwrap();
        assert!(unsaved.is_some(), "the person is told");
        let ended = store.add_tracks(id, &[track()]).unwrap_err();
        assert_eq!(ended.code, ErrorCode::InvalidState);
    }
}
