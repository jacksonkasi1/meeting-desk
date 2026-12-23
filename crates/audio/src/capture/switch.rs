//! Changing microphones without ending the recording.
//!
//! Every microphone in the new choice gets a new track, so a track always
//! holds one unbroken choice. A microphone that stays keeps running and moves
//! to its new track between two chunks. One that is new is opened before
//! anything else changes, so a failure leaves the recording as it was.

use std::{
    sync::{atomic::Ordering, Arc},
    time::{Duration, Instant},
};

use md_types::{AppError, BlockWriter, ErrorCode, Result, TrackSource};

use super::{check_sources, shared::lock, Capture, CaptureTrack, DeviceHandle, Phase};

/// Longest the change waits for a microphone that is no longer needed.
const CLOSE_WITHIN: Duration = Duration::from_secs(5);
/// Both run this long, two chunks, so that no speech falls between them.
const OVERLAP: Duration = Duration::from_millis(100);

impl Capture {
    /// Continues the running or paused recording with other microphones.
    /// `writers` receives the new tracks once every microphone is open and
    /// returns one writer for each. On an error nothing has changed.
    pub fn switch(
        &self,
        sources: &[TrackSource],
        writers: impl FnOnce(&[CaptureTrack]) -> Result<Vec<Box<dyn BlockWriter>>>,
    ) -> Result<()> {
        check_sources(sources)?;
        let mut phase = lock(&self.phase);
        let Phase::Recording(threads) = &mut *phase else {
            return Err(AppError::new(
                ErrorCode::InvalidState,
                "There is no recording in progress.",
            ));
        };
        if let Some(fault) = self.shared.fault() {
            return Err(fault);
        }

        // Levels keep flowing while a slow microphone opens.
        let current = lock(&self.devices).clone();
        let mut next: Vec<Arc<DeviceHandle>> = Vec::new();
        let mut opened = Opened(vec![]);
        for source in sources {
            let kept = current.iter().find(|h| h.serves(source));
            let handle = match kept {
                Some(handle) => Arc::clone(handle),
                None => {
                    let handle = Arc::new(self.open_device(source)?);
                    opened.0.push(Arc::clone(&handle));
                    handle
                }
            };
            next.push(handle);
        }

        let tracks: Vec<CaptureTrack> = next
            .iter()
            .zip(sources)
            .flat_map(|(handle, source)| handle.tracks(source))
            .collect();
        let writers = writers(&tracks)?;
        // Audio starts to flow into the new tracks here.
        let first = lock(&self.tracks).len() as u32;
        threads.extend(self.attach(&next, writers, first)?);
        opened.0.clear();
        lock(&self.tracks).extend(tracks);
        *lock(&self.devices) = next.clone();

        let unused: Vec<_> = current
            .into_iter()
            .filter(|old| !next.iter().any(|new| Arc::ptr_eq(old, new)))
            .collect();
        if !unused.is_empty() {
            std::thread::sleep(OVERLAP);
            self.retire(&unused, Instant::now() + CLOSE_WITHIN);
        }
        Ok(())
    }

    /// Closes microphones and saves the end of their tracks.
    fn retire(&self, devices: &[Arc<DeviceHandle>], deadline: Instant) {
        Self::close_devices(devices, deadline);
        for handle in devices {
            handle.device.set_feeds(vec![]);
            for track in handle.device.tracks() {
                self.lost
                    .fetch_add(track.dropped.swap(0, Ordering::Relaxed), Ordering::Relaxed);
            }
        }
    }
}

/// Microphones opened for a change that has not happened yet.
struct Opened(Vec<Arc<DeviceHandle>>);

impl Drop for Opened {
    fn drop(&mut self) {
        if !self.0.is_empty() {
            Capture::close_devices(&self.0, Instant::now() + CLOSE_WITHIN);
        }
    }
}
