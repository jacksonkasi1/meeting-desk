//! State shared by the capture threads and the caller.

use std::sync::{
    atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, AtomicUsize, Ordering},
    Arc, Mutex, MutexGuard, PoisonError,
};

use md_types::AppError;

use crate::{
    clock::{Clock, Timeline},
    level::Level,
};

/// Nothing guarded here is left half-updated by a panic, and losing the
/// recording over a poisoned lock would be worse than continuing.
pub fn lock<T: ?Sized>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct Shared {
    pub clock: Arc<dyn Clock>,
    pub timeline: Mutex<Timeline>,
    pub blocks: AtomicU32,
    pub gaps: AtomicU32,
    /// End of the latest block, so the duration never falls short of it.
    pub last_end_us: AtomicI64,
    /// The microphones are muted: their tracks get silence of the same
    /// length, so the time of every track stays the same. The sound of the
    /// Mac is recorded as before.
    pub muted: AtomicBool,
    fault: Mutex<Option<AppError>>,
    faulted: AtomicBool,
}

impl Shared {
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            clock,
            timeline: Mutex::default(),
            blocks: AtomicU32::new(0),
            gaps: AtomicU32::new(0),
            last_end_us: AtomicI64::new(0),
            muted: AtomicBool::new(false),
            fault: Mutex::new(None),
            faulted: AtomicBool::new(false),
        }
    }

    /// Ends the recording for good. The first fault wins.
    pub fn fail(&self, error: AppError) {
        log::error!("recording stopped by a fault: {:?}", error.code);
        lock(&self.fault).get_or_insert(error);
        self.faulted.store(true, Ordering::Release);
        lock(&self.timeline).halt(self.clock.now_us());
    }

    pub fn fault(&self) -> Option<AppError> {
        lock(&self.fault).clone()
    }

    pub fn faulted(&self) -> bool {
        self.faulted.load(Ordering::Acquire)
    }
}

/// One track's live state.
pub struct TrackStatus {
    pub label: String,
    /// The sound of the Mac, which is often silent for good reasons.
    pub computer: bool,
    pub connected: AtomicBool,
    /// Latest level and the host time it was measured.
    pub level: Mutex<(Level, i64)>,
    /// Frames discarded because the writer was too far behind.
    pub dropped: AtomicU64,
    /// Chunks waiting for the writer.
    pub queued: AtomicUsize,
    /// `f32` bits.
    drift: AtomicU32,
}

impl TrackStatus {
    pub fn new(label: String, now: i64) -> Self {
        Self {
            label,
            computer: false,
            connected: AtomicBool::new(true),
            level: Mutex::new((Level::FLOOR, now)),
            dropped: AtomicU64::new(0),
            queued: AtomicUsize::new(0),
            drift: AtomicU32::new(0),
        }
    }

    pub fn drift_ppm(&self) -> f32 {
        f32::from_bits(self.drift.load(Ordering::Relaxed))
    }

    pub fn set_drift_ppm(&self, ppm: f32) {
        self.drift.store(ppm.to_bits(), Ordering::Relaxed);
    }
}
