//! Recording from one or more microphones.
//!
//! ```text
//! recorder delivery thread (per device) ── pooled chunks ──► writer thread (per track)
//!   drift, levels, pause gate                               10 s blocks, BlockWriter
//! supervisor thread (per device): reopens the same microphone after a failure
//! ```

mod device;
mod feed;
mod mic;
mod shared;
mod supervisor;
mod switch;
#[cfg(test)]
mod tests;
mod track_writer;

use std::{
    collections::HashSet,
    sync::{
        atomic::{AtomicU32, AtomicU64, Ordering},
        mpsc::{channel, Sender},
        Arc, Mutex,
    },
    thread::{Builder, JoinHandle},
    time::{Duration, Instant},
};

use md_types::{AppError, BlockWriter, ErrorCode, Result, TrackLevel, TrackSource, SAMPLE_RATE};

use crate::{
    clock::{Clock, HostClock},
    level::Level,
};
use device::Device;
use mic::{ComputerSound, DeviceMic, Microphone, CHUNK_FRAMES};
use shared::{lock, Shared, TrackStatus};
use supervisor::{Backoff, Control, Supervisor};
use track_writer::TrackWriter;

/// A level older than this describes a microphone that has stopped sending.
const STALE_LEVEL_US: i64 = 1_000_000;

#[derive(Debug, Clone, PartialEq)]
pub struct CaptureConfig {
    /// Audio per block: normally the most a crash can lose.
    pub block: Duration,
    /// Audio each track holds in memory while its writer is busy. Beyond this
    /// audio is dropped, counted and marked as a gap.
    pub queue: Duration,
    /// Longest `stop` waits for microphones and writers together.
    pub stop_timeout: Duration,
}

impl Default for CaptureConfig {
    fn default() -> Self {
        Self {
            block: Duration::from_secs(10),
            queue: Duration::from_secs(30),
            stop_timeout: Duration::from_secs(20),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureTrack {
    /// The device's name, plus "channel N" when channels are separate.
    pub label: String,
    pub participant: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CaptureReport {
    /// Meeting time, excluding pauses.
    pub duration_ms: i64,
    /// Lost frames at 16 kHz, all tracks. Audio missing because a device was
    /// disconnected is a gap, not a dropped frame.
    pub dropped_frames: u64,
    /// Blocks stored with `gap_before`, all tracks.
    pub gaps: u32,
    /// Per track of every microphone used; positive when the device clock runs fast. 0 until about a
    /// minute has been measured.
    pub drift_ppm: Vec<f32>,
}

/// Open microphones, and at most one recording made from them.
pub struct Capture {
    config: CaptureConfig,
    shared: Arc<Shared>,
    /// In use now. Replaced as a whole, so a copy is always consistent.
    devices: Mutex<Vec<Arc<DeviceHandle>>>,
    /// Every track so far, including those of microphones no longer used.
    tracks: Mutex<Vec<CaptureTrack>>,
    /// For the final report, one per track.
    measured: Mutex<Vec<Arc<TrackStatus>>>,
    lost: Arc<AtomicU64>,
    /// Held while microphones change, start or stop.
    phase: Mutex<Phase>,
    backoff: Backoff,
    microphone: MicrophoneFactory,
}

type MicrophoneFactory = Box<dyn Fn(&TrackSource) -> Box<dyn Microphone> + Send + Sync>;

struct DeviceHandle {
    id: String,
    separate: bool,
    /// Recording index of its first track.
    first_track: AtomicU32,
    device: Arc<Device>,
    control: Sender<Control>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl DeviceHandle {
    fn serves(&self, source: &TrackSource) -> bool {
        self.id == source.device_id && self.separate == source.separate_channels
    }

    fn tracks(&self, source: &TrackSource) -> Vec<CaptureTrack> {
        let statuses = self.device.tracks();
        statuses
            .iter()
            .map(|status| CaptureTrack {
                label: status.label.clone(),
                participant: source.participant.clone(),
            })
            .collect()
    }
}

enum Phase {
    Open,
    Recording(Vec<JoinHandle<()>>),
    Stopped(CaptureReport),
}

impl Capture {
    /// Opens every microphone; levels flow at once. Fails if any of them
    /// cannot be opened.
    pub fn open(sources: &[TrackSource]) -> Result<Self> {
        Self::open_with(sources, CaptureConfig::default())
    }

    pub fn open_with(sources: &[TrackSource], config: CaptureConfig) -> Result<Self> {
        let backoff = Backoff {
            first: Duration::from_millis(250),
            longest: Duration::from_secs(10),
        };
        Self::build(sources, config, Arc::new(HostClock), backoff, |source| {
            if source.is_computer() {
                Box::new(ComputerSound)
            } else {
                Box::new(DeviceMic {
                    id: source.device_id.clone(),
                })
            }
        })
    }

    fn build(
        sources: &[TrackSource],
        config: CaptureConfig,
        clock: Arc<dyn Clock>,
        backoff: Backoff,
        microphone: impl Fn(&TrackSource) -> Box<dyn Microphone> + Send + Sync + 'static,
    ) -> Result<Self> {
        check_sources(sources)?;
        let capture = Self {
            config,
            shared: Arc::new(Shared::new(clock)),
            devices: Mutex::default(),
            tracks: Mutex::default(),
            measured: Mutex::default(),
            lost: Arc::default(),
            phase: Mutex::new(Phase::Open),
            backoff,
            microphone: Box::new(microphone),
        };
        // On an error, dropping `capture` closes the devices already open.
        for source in sources {
            let handle = Arc::new(capture.open_device(source)?);
            let mut tracks = lock(&capture.tracks);
            handle
                .first_track
                .store(tracks.len() as u32, Ordering::Relaxed);
            tracks.extend(handle.tracks(source));
            drop(tracks);
            lock(&capture.devices).push(handle);
        }
        Ok(capture)
    }

    /// Opens a microphone. Its levels flow at once, its audio goes nowhere yet.
    fn open_device(&self, source: &TrackSource) -> Result<DeviceHandle> {
        let backoff = self.backoff;
        let (control, control_rx) = channel();
        let mut supervisor = Supervisor::new((self.microphone)(source), control.clone());
        let (mut open, info) = supervisor.open()?;

        let separate = source.separate_channels && info.channels > 1;
        let count = if separate { info.channels } else { 1 };
        let now = self.shared.clock.now_us();
        let statuses = (1..=count)
            .map(|channel| {
                let label = if separate {
                    format!("{} channel {channel}", info.name)
                } else {
                    info.name.clone()
                };
                let mut status = TrackStatus::new(label, now);
                status.computer = source.is_computer();
                Arc::new(status)
            })
            .collect();

        let device = Arc::new(Device::new(Arc::clone(&self.shared), statuses, separate));
        open.start(device.sink())?;
        let (supervised, lost) = (Arc::clone(&device), Arc::clone(&self.lost));
        let thread = spawn("md-audio-device", move || {
            supervisor.run(&supervised, open, &control_rx, backoff, &lost);
        })?;
        Ok(DeviceHandle {
            id: source.device_id.clone(),
            separate: source.separate_channels,
            first_track: AtomicU32::new(0),
            device,
            control,
            thread: Mutex::new(Some(thread)),
        })
    }

    /// One per device, or one per channel for separate channels, in order.
    /// Tracks added by `switch` follow the earlier ones.
    pub fn tracks(&self) -> Vec<CaptureTrack> {
        lock(&self.tracks).clone()
    }

    /// Starts recording: one writer per track, in the order of `tracks()`.
    pub fn start(&self, writers: Vec<Box<dyn BlockWriter>>) -> Result<()> {
        let mut phase = lock(&self.phase);
        if !matches!(*phase, Phase::Open) {
            return Err(AppError::new(
                ErrorCode::InvalidState,
                "This recording has already started.",
            ));
        }
        let devices = lock(&self.devices).clone();
        for status in devices.iter().flat_map(|h| h.device.tracks()) {
            status.dropped.store(0, Ordering::Relaxed);
        }
        let threads = self.attach(&devices, writers, 0)?;
        lock(&self.shared.timeline).run(self.shared.clock.now_us());
        *phase = Phase::Recording(threads);
        Ok(())
    }

    /// Sends the audio of `devices` to new tracks, numbered from `first`. A
    /// device already recording moves over between two chunks. On an error no
    /// device has moved.
    fn attach(
        &self,
        devices: &[Arc<DeviceHandle>],
        writers: Vec<Box<dyn BlockWriter>>,
        first: u32,
    ) -> Result<Vec<JoinHandle<()>>> {
        let statuses: Vec<_> = devices
            .iter()
            .flat_map(|h| h.device.tracks().iter().cloned())
            .collect();
        if writers.len() != statuses.len() {
            return Err(AppError::internal("Each track needs exactly one writer."));
        }
        let chunks = chunks_in(self.config.queue);
        let block_frames = (chunks_in(self.config.block)) * CHUNK_FRAMES;
        // Short blocks should not wait a whole second in memory.
        let idle = self.config.block.min(Duration::from_secs(1));

        let mut feeds = Vec::new();
        let mut threads = Vec::new();
        for (status, writer) in statuses.iter().zip(writers) {
            let (feed, receiver) = feed::feed(chunks, CHUNK_FRAMES, Arc::clone(status));
            let writer = TrackWriter::new(writer, Arc::clone(&self.shared), block_frames);
            // If this fails, dropping `feeds` ends the threads made so far.
            threads.push(spawn("md-audio-writer", move || {
                writer.run(&receiver, idle)
            })?);
            feeds.push(feed);
        }
        let mut feeds = feeds.into_iter();
        let mut index = first;
        for handle in devices {
            let count = handle.device.tracks().len();
            handle.first_track.store(index, Ordering::Relaxed);
            index += count as u32;
            handle
                .device
                .set_feeds(feeds.by_ref().take(count).collect());
        }
        lock(&self.measured).extend(statuses);
        Ok(threads)
    }

    /// Stops the meeting clock. Audio already captured is still saved.
    pub fn pause(&self) {
        lock(&self.shared.timeline).halt(self.shared.clock.now_us());
    }

    /// No effect unless paused; a faulted recording stays stopped.
    pub fn resume(&self) {
        let phase = lock(&self.phase);
        if matches!(*phase, Phase::Recording(_)) && !self.shared.faulted() {
            lock(&self.shared.timeline).run(self.shared.clock.now_us());
        }
    }

    /// Records silence in place of every microphone until it is taken back.
    /// The sound of the Mac, the clock and the tracks go on as they were, and
    /// microphones chosen meanwhile are muted too.
    pub fn set_muted(&self, muted: bool) {
        self.shared.muted.store(muted, Ordering::Release);
    }

    pub fn muted(&self) -> bool {
        self.shared.muted.load(Ordering::Acquire)
    }

    /// Saves the final partial blocks and closes the microphones, within
    /// `stop_timeout`. Check `fault()` afterwards: a failed or unfinished
    /// write is reported there, and the audio before it is kept. Further
    /// calls return the same report.
    pub fn stop(&self) -> Result<CaptureReport> {
        let mut phase = lock(&self.phase);
        if let Phase::Stopped(report) = &*phase {
            return Ok(report.clone());
        }
        lock(&self.shared.timeline).halt(self.shared.clock.now_us());
        let deadline = Instant::now() + self.config.stop_timeout;
        let devices = lock(&self.devices).clone();
        Self::close_devices(&devices, deadline);
        // Ends the writer threads once they have drained their queues.
        for handle in &devices {
            handle.device.set_feeds(vec![]);
        }

        let mut finished = true;
        if let Phase::Recording(threads) = std::mem::replace(&mut *phase, Phase::Open) {
            for thread in threads {
                finished &= join_until(thread, deadline);
            }
        }
        if !finished {
            self.shared.fail(
                AppError::new(
                    ErrorCode::StorageUnavailable,
                    "The end of the recording could not be saved in time.",
                )
                .with_action("Check the storage location. Audio saved before this is kept."),
            );
        }
        let report = self.report();
        *phase = Phase::Stopped(report.clone());
        Ok(report)
    }

    fn close_devices(devices: &[Arc<DeviceHandle>], deadline: Instant) {
        for handle in devices {
            let _ = handle.control.send(Control::Stop);
        }
        for handle in devices {
            let Some(thread) = lock(&handle.thread).take() else {
                continue;
            };
            // A disconnected device has nothing left to deliver, and may be
            // inside a slow attempt to reopen. It ends on its own.
            let deadline = if handle.device.is_connected() {
                deadline
            } else {
                deadline.min(Instant::now() + Duration::from_secs(1))
            };
            if !join_until(thread, deadline) {
                log::warn!("a microphone is still closing in the background");
            }
        }
    }

    fn report(&self) -> CaptureReport {
        let elapsed = lock(&self.shared.timeline).elapsed_us(self.shared.clock.now_us());
        let duration = elapsed.max(self.shared.last_end_us.load(Ordering::Relaxed));
        CaptureReport {
            duration_ms: duration / 1_000,
            dropped_frames: self.lost.load(Ordering::Relaxed)
                + self
                    .statuses()
                    .iter()
                    .map(|t| t.dropped.load(Ordering::Relaxed))
                    .sum::<u64>(),
            gaps: self.shared.gaps.load(Ordering::Relaxed),
            drift_ppm: lock(&self.measured).iter().map(|t| t.drift_ppm()).collect(),
        }
    }

    /// Of the microphones in use now.
    fn statuses(&self) -> Vec<Arc<TrackStatus>> {
        let devices = lock(&self.devices);
        devices
            .iter()
            .flat_map(|h| h.device.tracks().iter().cloned())
            .collect()
    }

    /// Of the microphones in use now.
    pub fn levels(&self) -> Vec<TrackLevel> {
        let devices = lock(&self.devices).clone();
        let muted = self.muted();
        devices
            .iter()
            .flat_map(|h| {
                let first = h.first_track.load(Ordering::Relaxed);
                (first..).zip(h.device.tracks())
            })
            .map(|(index, track)| {
                let connected = track.connected.load(Ordering::Acquire);
                // What is shown is what is recorded: nothing, while muted.
                let level = if muted && !track.computer {
                    Level::FLOOR
                } else {
                    self.current_level(track, connected)
                };
                TrackLevel {
                    index,
                    label: track.label.clone(),
                    rms_db: level.rms_db,
                    peak_db: level.peak_db,
                    clipping: level.clipping,
                    silent: level.silent,
                    connected,
                }
            })
            .collect()
    }

    fn current_level(&self, track: &TrackStatus, connected: bool) -> Level {
        let (level, at) = *lock(&track.level);
        let fresh = self.shared.clock.now_us() - at < STALE_LEVEL_US;
        if connected && fresh {
            level
        } else {
            Level::FLOOR
        }
    }

    /// Problems the user should see now, in plain language.
    pub fn warnings(&self) -> Vec<String> {
        let queue = chunks_in(self.config.queue);
        let mut out = Vec::new();
        let statuses = self.statuses();
        let connected: Vec<bool> = statuses
            .iter()
            .map(|t| t.connected.load(Ordering::Acquire))
            .collect();
        let mut microphones = statuses.iter().zip(&connected).filter(|(t, _)| !t.computer);
        if !microphones.any(|(_, connected)| *connected) {
            out.push(
                "No microphone is connected. Audio captured so far is kept. \
                 Reconnect a microphone to continue."
                    .to_owned(),
            );
        }
        for (track, &connected) in statuses.iter().zip(&connected) {
            let label = &track.label;
            if !connected {
                out.push(format!("{label} is disconnected. Reconnecting."));
            } else if !track.computer && self.current_level(track, connected).digital_silence {
                out.push(format!(
                    "{label} is sending no signal. Check that it is not muted."
                ));
            }
            let dropped = track.dropped.load(Ordering::Relaxed);
            if dropped > 0 {
                let seconds = dropped as f64 / f64::from(SAMPLE_RATE);
                out.push(format!(
                    "Storage is too slow. {seconds:.1} s of {label} was lost."
                ));
            } else if track.queued.load(Ordering::Relaxed) > queue / 2 {
                out.push(format!("Storage is slow. {label} is waiting in memory."));
            }
        }
        out
    }

    /// Meeting time, excluding pauses.
    pub fn elapsed_ms(&self) -> i64 {
        lock(&self.shared.timeline).elapsed_us(self.shared.clock.now_us()) / 1_000
    }

    /// Blocks the writers have accepted, all tracks.
    pub fn blocks_written(&self) -> u32 {
        self.shared.blocks.load(Ordering::Relaxed)
    }

    /// Set when the recording has ended because audio could not be saved. A
    /// disconnected microphone is not a fault; see `levels` and `warnings`.
    pub fn fault(&self) -> Option<AppError> {
        self.shared.fault()
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

fn check_sources(sources: &[TrackSource]) -> Result<()> {
    let invalid = |message: &str| Err(AppError::new(ErrorCode::InvalidInput, message));
    if sources.is_empty() {
        return invalid("Choose at least one microphone.");
    }
    if sources.iter().any(|s| s.device_id.is_empty()) {
        return invalid("Choose a microphone for every track.");
    }
    let mut seen = HashSet::new();
    if !sources.iter().all(|s| seen.insert(&s.device_id)) {
        return invalid("The same microphone is selected more than once.");
    }
    Ok(())
}

fn chunks_in(duration: Duration) -> usize {
    let frames = duration.as_millis() as usize * SAMPLE_RATE as usize / 1_000;
    (frames / CHUNK_FRAMES).max(1)
}

fn spawn(name: &str, run: impl FnOnce() + Send + 'static) -> Result<JoinHandle<()>> {
    Builder::new()
        .name(name.into())
        .spawn(run)
        .map_err(|_| AppError::internal("The recording could not start a worker thread."))
}

/// False if the thread is still running at the deadline; it is then detached.
fn join_until(thread: JoinHandle<()>, deadline: Instant) -> bool {
    while !thread.is_finished() {
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    thread.join().is_ok()
}

const _: () = {
    const fn shared_between_threads<T: Send + Sync>() {}
    shared_between_threads::<Capture>();
};
