//! A clock moved by hand, microphones driven directly, and writers in memory.

use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, AtomicI64, AtomicU32, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

use handy_recorder::{AudioChunk, Sink};
use md_types::{AppError, BlockWriter, ErrorCode, PcmBlock, Result, TrackSource};

use crate::{
    capture::{
        device::DeviceSink,
        mic::{FailureHandler, MicInfo, Microphone, OpenMic, CHUNK_FRAMES},
        shared::lock,
        supervisor::Backoff,
        Capture, CaptureConfig,
    },
    clock::Clock,
};

pub const CHUNK_US: i64 = 50_000;

#[derive(Default)]
pub struct ManualClock(AtomicI64);

impl ManualClock {
    pub fn set(&self, us: i64) {
        self.0.store(us, Ordering::Release);
    }
    pub fn advance(&self, us: i64) {
        self.0.fetch_add(us, Ordering::AcqRel);
    }
}

impl Clock for ManualClock {
    fn now_us(&self) -> i64 {
        self.0.load(Ordering::Acquire)
    }
}

/// A microphone whose callback the test plays.
pub struct FakeDevice {
    channels: AtomicU32,
    sink: Mutex<Option<DeviceSink>>,
    on_failure: Mutex<Option<FailureHandler>>,
    pub refuse_open: AtomicBool,
    pub opens: AtomicU32,
}

impl FakeDevice {
    pub fn new(channels: u16) -> Arc<Self> {
        Arc::new(Self {
            channels: AtomicU32::new(channels.into()),
            sink: Mutex::default(),
            on_failure: Mutex::default(),
            refuse_open: AtomicBool::new(false),
            opens: AtomicU32::new(0),
        })
    }

    pub fn set_channels(&self, channels: u16) {
        self.channels.store(channels.into(), Ordering::Relaxed);
    }

    /// Delivers interleaved samples. False while the device is closed.
    pub fn push(&self, samples: &[f32]) -> bool {
        let channels = self.channels.load(Ordering::Relaxed) as u16;
        match &mut *lock(&self.sink) {
            Some(sink) => {
                sink.process_chunk(AudioChunk {
                    samples,
                    sample_rate: 16_000,
                    channels,
                    valid_frames: samples.len() / usize::from(channels),
                });
                true
            }
            None => false,
        }
    }

    pub fn unplug(&self) {
        self.refuse_open.store(true, Ordering::Release);
        let handler = lock(&self.on_failure).take().expect("the device is open");
        handler(AppError::new(ErrorCode::DeviceUnavailable, "unplugged"));
        wait("the device to close", || lock(&self.sink).is_none());
    }

    pub fn plug_in(&self) {
        self.refuse_open.store(false, Ordering::Release);
        wait("the device to reopen", || lock(&self.sink).is_some());
    }
}

struct FakeMicrophone(Arc<FakeDevice>);
struct FakeOpen(Arc<FakeDevice>);

impl Microphone for FakeMicrophone {
    fn open(&self, on_failure: FailureHandler) -> Result<Box<dyn OpenMic>> {
        self.0.opens.fetch_add(1, Ordering::Relaxed);
        if self.0.refuse_open.load(Ordering::Acquire) {
            return Err(AppError::new(ErrorCode::DeviceUnavailable, "not connected"));
        }
        *lock(&self.0.on_failure) = Some(on_failure);
        Ok(Box::new(FakeOpen(Arc::clone(&self.0))))
    }
}

impl OpenMic for FakeOpen {
    fn info(&self) -> MicInfo {
        MicInfo {
            name: "Fake".into(),
            channels: self.0.channels.load(Ordering::Relaxed) as u16,
        }
    }
    fn start(&mut self, sink: DeviceSink) -> Result<()> {
        *lock(&self.0.sink) = Some(sink);
        Ok(())
    }
    fn finish(self: Box<Self>) -> u64 {
        *lock(&self.0.sink) = None;
        0
    }
}

pub struct Block {
    pub start_us: i64,
    pub end_us: i64,
    pub gap: bool,
    pub samples: Vec<i16>,
}

/// What one track stored, and how its storage misbehaves.
#[derive(Default)]
pub struct Tape {
    pub blocks: Mutex<Vec<Block>>,
    pub fail_after: Mutex<Option<usize>>,
    pub hold: AtomicBool,
}

pub struct TapeWriter(pub Arc<Tape>);

impl BlockWriter for TapeWriter {
    fn write(&mut self, block: PcmBlock) -> Result<()> {
        while self.0.hold.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(1));
        }
        let mut blocks = lock(&self.0.blocks);
        if lock(&self.0.fail_after).is_some_and(|n| blocks.len() >= n) {
            return Err(AppError::new(ErrorCode::DiskFull, "The disk is full."));
        }
        blocks.push(Block {
            start_us: block.start_us,
            end_us: block.end_us,
            gap: block.gap_before,
            samples: block.samples.to_vec(),
        });
        Ok(())
    }
}

impl Tape {
    pub fn samples(&self) -> Vec<i16> {
        lock(&self.blocks)
            .iter()
            .flat_map(|b| b.samples.clone())
            .collect()
    }

    pub fn spans(&self) -> Vec<(i64, i64, bool)> {
        lock(&self.blocks)
            .iter()
            .map(|b| (b.start_us, b.end_us, b.gap))
            .collect()
    }

    /// Blocks are ordered, disjoint, and continuous unless marked.
    pub fn check_timeline(&self) {
        let mut end = 0;
        for (start_us, end_us, gap) in self.spans() {
            assert!(end_us > start_us, "an empty span");
            assert!(start_us >= end, "blocks overlap");
            if !gap {
                assert!(start_us - end <= 100_000, "an unmarked gap at {start_us}");
            }
            end = end_us;
        }
    }
}

pub struct Rig {
    pub clock: Arc<ManualClock>,
    pub capture: Capture,
    pub tapes: Vec<Arc<Tape>>,
    plugged: Arc<Mutex<HashMap<String, Arc<FakeDevice>>>>,
}

pub fn config() -> CaptureConfig {
    CaptureConfig {
        stop_timeout: Duration::from_secs(5),
        ..CaptureConfig::default()
    }
}

pub fn quick_backoff() -> Backoff {
    Backoff {
        first: Duration::from_millis(5),
        longest: Duration::from_millis(20),
    }
}

pub fn source(id: &str, separate_channels: bool) -> TrackSource {
    TrackSource {
        device_id: id.into(),
        separate_channels,
        participant: None,
    }
}

/// Opens a capture on fake devices without starting it.
pub fn open(devices: &[(&Arc<FakeDevice>, bool)], config: CaptureConfig) -> Rig {
    let clock = Arc::new(ManualClock::default());
    clock.set(1_000_000_000);
    let ids: Vec<String> = (0..devices.len()).map(|i| format!("fake:{i}")).collect();
    let by_id: HashMap<String, Arc<FakeDevice>> = ids
        .iter()
        .cloned()
        .zip(devices.iter().map(|d| Arc::clone(d.0)))
        .collect();
    let plugged = Arc::new(Mutex::new(by_id));
    let known = Arc::clone(&plugged);
    let sources: Vec<TrackSource> = ids
        .iter()
        .zip(devices)
        .map(|(id, d)| source(id, d.1))
        .collect();
    let capture = Capture::build(
        &sources,
        config,
        Arc::clone(&clock) as _,
        quick_backoff(),
        move |s| Box::new(FakeMicrophone(Arc::clone(&lock(&known)[&s.device_id]))),
    )
    .unwrap();
    let tapes = capture
        .tracks()
        .iter()
        .map(|_| Arc::new(Tape::default()))
        .collect();
    Rig {
        clock,
        capture,
        tapes,
        plugged,
    }
}

impl Rig {
    pub fn start(&self) {
        let writers = self
            .tapes
            .iter()
            .map(|t| Box::new(TapeWriter(Arc::clone(t))) as Box<_>)
            .collect();
        self.capture.start(writers).unwrap();
    }

    /// Makes another device available to `switch`.
    pub fn plug(&self, id: &str, device: &Arc<FakeDevice>) {
        lock(&self.plugged).insert(id.into(), Arc::clone(device));
    }

    /// Changes microphones; the new tracks get new tapes.
    pub fn switch(&mut self, sources: &[TrackSource]) -> Result<()> {
        let mut tapes = Vec::new();
        self.capture.switch(sources, |tracks| {
            Ok(tracks
                .iter()
                .map(|_| {
                    let tape = Arc::new(Tape::default());
                    tapes.push(Arc::clone(&tape));
                    Box::new(TapeWriter(tape)) as Box<_>
                })
                .collect())
        })?;
        self.tapes.extend(tapes);
        Ok(())
    }

    /// Lets the writers catch up, as real time would.
    pub fn throttle(&self) {
        for track in self.capture.statuses() {
            wait("a writer", || track.queued.load(Ordering::Relaxed) < 200);
        }
    }

    /// One chunk per device each 50 ms, with sample values from `signal`.
    pub fn play(&self, devices: &[&Arc<FakeDevice>], chunks: usize, signal: &mut Signal) {
        for _ in 0..chunks {
            self.clock.advance(CHUNK_US);
            let chunk = signal.chunk();
            for device in devices {
                device.push(&chunk);
            }
            self.throttle();
        }
    }
}

/// A counting signal, so lost, repeated or reordered samples are visible.
#[derive(Default)]
pub struct Signal(i64);

impl Signal {
    pub fn value(index: i64) -> i16 {
        // Never zero, and never at full scale.
        (index % 20_011 + 1) as i16
    }

    pub fn chunk(&mut self) -> Vec<f32> {
        let from = self.0;
        self.0 += CHUNK_FRAMES as i64;
        (from..self.0)
            .map(|i| f32::from(Self::value(i)) / 32_768.0)
            .collect()
    }
}

pub fn assert_counts(samples: &[i16], from: i64) {
    for (i, &s) in samples.iter().enumerate() {
        assert_eq!(s, Signal::value(from + i as i64), "sample {i}");
    }
}

pub fn wait(what: &str, done: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_micros(200));
    }
}
