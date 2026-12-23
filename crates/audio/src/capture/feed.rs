//! The bounded path from a delivery thread to one track's writer thread.
//!
//! Every buffer is allocated up front and circulates: free list, queue,
//! writer, free list. The queue therefore cannot grow, and the delivery
//! thread never waits; with no free buffer the audio is counted as lost.

use std::sync::{
    atomic::Ordering,
    mpsc::{sync_channel, Receiver, RecvTimeoutError, SyncSender},
    Arc,
};
use std::time::Duration;

use zeroize::{Zeroize, Zeroizing};

use super::shared::TrackStatus;
use crate::{drift::Discontinuity, pcm::to_i16};

/// Room for discontinuity notices, which are at least a second apart.
const NOTICE_SLOTS: usize = 64;

pub struct Chunk {
    /// Position of the first sample in the device's stream.
    pub first: i64,
    pub epoch: usize,
    pub start_us: i64,
    pub end_us: i64,
    pub suspect: bool,
    pub samples: Zeroizing<Vec<i16>>,
}

pub enum Message {
    Chunk(Chunk),
    Discontinuity(Discontinuity),
}

pub struct Feed {
    queue: SyncSender<Message>,
    free: Receiver<Zeroizing<Vec<i16>>>,
    status: Arc<TrackStatus>,
}

pub struct FeedReceiver {
    queue: Receiver<Message>,
    free: SyncSender<Zeroizing<Vec<i16>>>,
    status: Arc<TrackStatus>,
}

/// `buffers` chunks of at most `chunk_frames` samples. When a microphone moves
/// to a new track, two feeds briefly share one status and count together.
pub fn feed(buffers: usize, chunk_frames: usize, status: Arc<TrackStatus>) -> (Feed, FeedReceiver) {
    let (queue_tx, queue_rx) = sync_channel(buffers + NOTICE_SLOTS);
    let (free_tx, free_rx) = sync_channel(buffers);
    for _ in 0..buffers {
        let _ = free_tx.try_send(Zeroizing::new(Vec::with_capacity(chunk_frames)));
    }
    (
        Feed {
            queue: queue_tx,
            free: free_rx,
            status: Arc::clone(&status),
        },
        FeedReceiver {
            queue: queue_rx,
            free: free_tx,
            status,
        },
    )
}

impl Feed {
    /// Converts samples into a pooled buffer and queues them, or counts them as
    /// dropped. `chunk.samples` is filled here.
    pub fn push(&self, mut chunk: Chunk, samples: &[f32]) {
        let frames = samples.len();
        let sent = self.free.try_recv().ok().and_then(|mut buffer| {
            for &sample in samples {
                buffer.push(to_i16(sample));
            }
            chunk.samples = buffer;
            self.status.queued.fetch_add(1, Ordering::Relaxed);
            self.queue.try_send(Message::Chunk(chunk)).ok()
        });
        if sent.is_none()
            && self
                .status
                .dropped
                .fetch_add(frames as u64, Ordering::Relaxed)
                == 0
        {
            log::warn!("a track's writer is too slow; audio is being lost");
        }
    }

    pub fn notice(&self, discontinuity: Discontinuity) {
        let _ = self.queue.try_send(Message::Discontinuity(discontinuity));
    }
}

impl FeedReceiver {
    pub fn recv(&self, wait: Duration) -> Result<Message, RecvTimeoutError> {
        self.queue.recv_timeout(wait)
    }

    /// Wipes a chunk's buffer and returns it to the pool.
    pub fn recycle(&self, mut samples: Zeroizing<Vec<i16>>) {
        // Clears the contents and keeps the allocation.
        samples.zeroize();
        self.status.queued.fetch_sub(1, Ordering::Relaxed);
        let _ = self.free.try_send(samples);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(first: i64) -> Chunk {
        Chunk {
            first,
            epoch: 0,
            start_us: 0,
            end_us: 0,
            suspect: false,
            samples: Zeroizing::default(),
        }
    }

    #[test]
    fn a_full_pool_counts_losses_and_reuses_wiped_buffers() {
        let status = Arc::new(TrackStatus::new("t".into(), 0));
        let (feed, receiver) = feed(2, 4, Arc::clone(&status));
        for i in 0..3 {
            feed.push(chunk(i * 4), &[0.5; 4]);
        }
        assert_eq!(status.dropped.load(Ordering::Relaxed), 4);
        assert_eq!(status.queued.load(Ordering::Relaxed), 2);
        let Ok(Message::Chunk(c)) = receiver.recv(Duration::ZERO) else {
            panic!("no chunk")
        };
        assert_eq!(c.samples.as_slice(), [16_384; 4]);
        let address = c.samples.as_ptr();
        receiver.recycle(c.samples);
        feed.push(chunk(12), &[0.25]);
        let _ = receiver.recv(Duration::ZERO);
        let Ok(Message::Chunk(c)) = receiver.recv(Duration::ZERO) else {
            panic!("no chunk")
        };
        assert_eq!((c.first, c.samples.as_slice()), (12, &[8_192][..]));
        assert_eq!(c.samples.as_ptr(), address);
    }
}
