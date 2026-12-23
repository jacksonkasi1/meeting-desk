//! One thread per track: joins chunks into blocks and hands them to the store.

use std::{
    panic::{catch_unwind, AssertUnwindSafe},
    sync::{atomic::Ordering, mpsc::RecvTimeoutError, Arc},
    time::Duration,
};

use md_types::{AppError, BlockWriter, PcmBlock};
use zeroize::{Zeroize, Zeroizing};

use super::{
    feed::{Chunk, FeedReceiver, Message},
    shared::Shared,
};
use crate::{drift::Discontinuity, pcm::frames_to_us};

/// Missing time around a pause that is worth reporting as a gap.
const PAUSE_GAP_US: i64 = 100_000;
/// A block waits this much past its size for a possible gap to be settled.
const SUSPECT_SLACK_FRAMES: usize = 5 * 16_000;

/// The block being filled.
struct Pending {
    samples: Zeroizing<Vec<i16>>,
    first: i64,
    start_us: i64,
    end_us: i64,
    gap: bool,
}

pub struct TrackWriter {
    writer: Box<dyn BlockWriter>,
    shared: Arc<Shared>,
    block_frames: usize,
    pending: Pending,
    epoch: Option<usize>,
    next_index: i64,
    /// Audio is known to be missing before the next chunk.
    gap_next: bool,
    written_end_us: i64,
}

impl TrackWriter {
    pub fn new(writer: Box<dyn BlockWriter>, shared: Arc<Shared>, block_frames: usize) -> Self {
        Self {
            writer,
            shared,
            block_frames,
            pending: Pending {
                samples: buffer(block_frames),
                first: 0,
                start_us: 0,
                end_us: 0,
                gap: false,
            },
            epoch: None,
            next_index: 0,
            gap_next: false,
            written_end_us: 0,
        }
    }

    /// Runs until the feed closes or a write fails. A partial block is saved
    /// once `idle` passes with no audio: during a pause or an outage there is
    /// no reason to keep it only in memory.
    pub fn run(mut self, feed: &FeedReceiver, idle: Duration) {
        loop {
            let result = match feed.recv(idle) {
                Ok(Message::Chunk(chunk)) => {
                    self.writer.preview(chunk.start_us, &chunk.samples);
                    let result = self.append(&chunk);
                    feed.recycle(chunk.samples);
                    result
                }
                Ok(Message::Discontinuity(found)) => self.shift(found),
                Err(RecvTimeoutError::Timeout) => self.flush(),
                Err(RecvTimeoutError::Disconnected) => {
                    if let Err(error) = self.flush() {
                        self.shared.fail(error);
                    }
                    return;
                }
            };
            if let Err(error) = result {
                self.shared.fail(error);
                return;
            }
        }
    }

    fn append(&mut self, chunk: &Chunk) -> Result<(), AppError> {
        let same_epoch = self.epoch == Some(chunk.epoch);
        let contiguous = same_epoch && self.next_index == chunk.first && !self.gap_next;
        let full = self.pending.samples.len() + chunk.samples.len() > self.block_frames;
        if !contiguous || (full && !self.may_wait(chunk)) {
            self.flush()?;
        }
        if self.pending.samples.is_empty() {
            let start = chunk.start_us.max(self.written_end_us);
            self.pending.first = chunk.first;
            // Continuous audio starts exactly where the last block ended.
            self.pending.start_us = if contiguous {
                self.written_end_us
            } else {
                start
            };
            self.pending.gap =
                !contiguous && (same_epoch || chunk.start_us - self.written_end_us > PAUSE_GAP_US);
            self.gap_next = false;
        }
        self.pending.samples.extend_from_slice(&chunk.samples);
        self.pending.end_us = chunk.end_us;
        self.epoch = Some(chunk.epoch);
        self.next_index = chunk.first + chunk.samples.len() as i64;
        if self.pending.samples.len() >= self.block_frames && !self.may_wait(chunk) {
            self.flush()?;
        }
        Ok(())
    }

    /// Late audio may follow a gap. Holding the block open until that is known
    /// lets the gap be placed exactly.
    fn may_wait(&self, chunk: &Chunk) -> bool {
        chunk.suspect
            && self.pending.samples.len() + chunk.samples.len()
                <= self.block_frames + SUSPECT_SLACK_FRAMES
    }

    /// Splits or moves the pending block when a gap is found inside it.
    fn shift(&mut self, found: Discontinuity) -> Result<(), AppError> {
        let Discontinuity { at, shift_us } = found;
        if at >= self.next_index {
            self.flush()?;
            self.gap_next = true;
            return Ok(());
        }
        let len = self.pending.samples.len();
        if len == 0 {
            // The loss fell in audio already written or in a pause.
            return Ok(());
        }
        let mut tail_end = self.pending.end_us + shift_us;
        if at > self.pending.first {
            let offset = (at - self.pending.first) as usize;
            let span = self.pending.end_us - self.pending.start_us;
            let split_us = self.pending.start_us + span * offset as i64 / len as i64;
            let mut tail = buffer(self.block_frames);
            tail.extend_from_slice(&self.pending.samples[offset..]);
            self.pending.samples[offset..].zeroize();
            self.pending.samples.truncate(offset);
            self.pending.end_us = split_us;
            self.write_pending(tail)?;
            self.pending.first = at;
            self.pending.start_us = (split_us + shift_us).max(self.written_end_us);
            self.pending.gap = true;
        } else {
            self.pending.start_us += shift_us;
            self.pending.gap |= at == self.pending.first
                || self.pending.start_us - self.written_end_us > PAUSE_GAP_US;
        }
        tail_end = tail_end.max(self.pending.start_us);
        self.pending.end_us = tail_end;
        Ok(())
    }

    fn flush(&mut self) -> Result<(), AppError> {
        if self.pending.samples.is_empty() {
            return Ok(());
        }
        self.write_pending(buffer(self.block_frames))
    }

    /// Writes the pending samples and leaves `next` in their place.
    fn write_pending(&mut self, next: Zeroizing<Vec<i16>>) -> Result<(), AppError> {
        let samples = std::mem::replace(&mut self.pending.samples, next);
        // The start may have been held back to the previous block's end. Time
        // still has to advance, or the samples could not be mapped onto it.
        let least = frames_to_us(samples.len() as i64) / 2;
        let end_us = self
            .pending
            .end_us
            .max(self.pending.start_us + least.max(1));
        let gap = self.pending.gap;
        let block = PcmBlock {
            start_us: self.pending.start_us,
            end_us,
            gap_before: gap,
            samples,
        };
        self.pending.gap = false;
        let writer = &mut self.writer;
        catch_unwind(AssertUnwindSafe(|| writer.write(block)))
            .unwrap_or_else(|_| Err(AppError::internal("Saving the recording failed.")))?;
        self.written_end_us = end_us;
        self.shared.last_end_us.fetch_max(end_us, Ordering::Relaxed);
        self.shared.blocks.fetch_add(1, Ordering::Relaxed);
        self.shared
            .gaps
            .fetch_add(u32::from(gap), Ordering::Relaxed);
        Ok(())
    }
}

/// Large enough never to reallocate, which would leave an unwiped copy.
fn buffer(block_frames: usize) -> Zeroizing<Vec<i16>> {
    Zeroizing::new(Vec::with_capacity(block_frames + SUSPECT_SLACK_FRAMES))
}
