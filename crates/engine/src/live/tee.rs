//! Copies the audio of a recording to the preview without holding it up.

use crate::speakers::Side;
use md_types::*;
use std::sync::mpsc::SyncSender;
use std::sync::Arc;
use zeroize::Zeroizing;

/// Where the audio of one track goes, and which side of a call it holds.
pub type Track = (Side, Box<dyn BlockWriter>);

pub struct Heard {
    /// Which set of microphones: it changes when the user picks others.
    pub group: usize,
    /// What each track of that set holds.
    pub sides: Arc<[Side]>,
    pub track: usize,
    pub start_us: i64,
    pub samples: Zeroizing<Vec<i16>>,
}

/// Passes blocks to the encrypted store and copies audio to the preview.
struct Tee {
    writer: Box<dyn BlockWriter>,
    group: usize,
    sides: Arc<[Side]>,
    track: usize,
    preview: SyncSender<Heard>,
}

pub fn tee(
    tracks: Vec<Track>,
    group: usize,
    preview: &SyncSender<Heard>,
) -> Vec<Box<dyn BlockWriter>> {
    let sides: Arc<[Side]> = tracks.iter().map(|t| t.0).collect();
    tracks
        .into_iter()
        .enumerate()
        .map(|(track, (_, writer))| {
            Box::new(Tee {
                writer,
                group,
                sides: sides.clone(),
                track,
                preview: preview.clone(),
            }) as Box<dyn BlockWriter>
        })
        .collect()
}

impl BlockWriter for Tee {
    fn write(&mut self, block: PcmBlock) -> Result<()> {
        self.writer.write(block)
    }

    fn preview(&mut self, start_us: i64, samples: &[i16]) {
        // Dropped if the preview is busy: the recording never waits for it.
        let _ = self.preview.try_send(Heard {
            group: self.group,
            sides: self.sides.clone(),
            track: self.track,
            start_us,
            samples: Zeroizing::new(samples.to_vec()),
        });
    }
}
