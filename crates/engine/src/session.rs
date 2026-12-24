//! One live recording: capture into encrypted blocks, watched by a monitor
//! that reports status and ends the recording if it can't continue safely.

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
}

pub struct Stopped {
    pub has_audio: bool,
    pub fault: Option<AppError>,
}

struct Shared {
    meeting_id: String,
    title: Mutex<String>,
    language: Mutex<Option<String>>,
    sources: Mutex<Vec<TrackSource>>,
    capture: Capture,
    phase: Mutex<RecordingPhase>,
    free_bytes: std::sync::atomic::AtomicU64,
    done: AtomicBool,
}

impl Session {
    pub fn start(
        store: &Store,
        title: &str,
        sources: &[TrackSource],
        language: Option<String>,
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
        let title = Some(title.trim())
            .filter(|t| !t.is_empty())
            .unwrap_or("Untitled meeting")
            .to_owned();
        let (meeting, tracks) = store.create_meeting(
            NewMeeting {
                title: title.clone(),
                origin: MeetingOrigin::Recorded,
                source_name: None,
                language: language.clone(),
                expected_speakers: None,
            },
            store.settings()?.recovery,
            &tracks,
        )?;
        let started = store.check_encryption(&meeting.id).and_then(|()| {
            let writers = tracks
                .iter()
                .map(|t| Ok((Side::of(t), store.block_writer(&meeting.id, &t.id)?)))
                .collect::<Result<Vec<_>>>()?;
            store.set_meeting_status(&meeting.id, MeetingStatus::Recording)?;
            capture.start(listen(&meeting.id, writers))
        });
        if let Err(e) = started {
            // Nothing was recorded, so leave no empty meeting behind.
            let _ = store.delete_meeting(&meeting.id);
            return Err(e);
        }
        let shared = Arc::new(Shared {
            meeting_id: meeting.id,
            title: Mutex::new(title),
            language: Mutex::new(language),
            sources: Mutex::new(sources),
            capture,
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
        })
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
        let duration = match &report {
            Ok(r) => r.duration_ms,
            Err(_) => self.shared.capture.elapsed_ms(),
        };
        store.set_meeting_duration(id, duration)?;
        store.finish_audio(id)?;
        if let Ok(r) = &report {
            let detail = format!(
                "duration_ms={} dropped_frames={} gaps={} drift_ppm={:?}",
                r.duration_ms, r.dropped_frames, r.gaps, r.drift_ppm
            );
            store.audit("recording_finished", Some(id), &detail)?;
        }
        Ok(Stopped {
            has_audio: self.shared.capture.blocks_written() > 0,
            // Reported even when it happens while saving the last block.
            fault: self.shared.capture.fault(),
        })
    }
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
            Ok(listen(writers))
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
            elapsed_ms: self.capture.elapsed_ms(),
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
