//! One output track of a decoded file: resampling and block cutting.

use md_types::{BlockWriter, PcmBlock, Result, SAMPLE_RATE};
use zeroize::Zeroizing;

use super::resample::Resampler;
use crate::pcm::{frames_to_us, to_i16};

const BLOCK_FRAMES: usize = 10 * SAMPLE_RATE as usize;

pub struct TrackEncoder {
    resampler: Resampler,
    blocks: Blocks,
}

struct Blocks {
    writer: Box<dyn BlockWriter>,
    samples: Zeroizing<Vec<i16>>,
    /// Pipeline frames from the start of the file to the next sample.
    position: i64,
    gap: bool,
}

impl TrackEncoder {
    pub fn new(writer: Box<dyn BlockWriter>, rate: u32) -> Result<Self> {
        Ok(Self {
            resampler: Resampler::new(rate)?,
            blocks: Blocks {
                writer,
                samples: buffer(),
                position: 0,
                gap: false,
            },
        })
    }

    pub fn push(&mut self, samples: &[f32]) -> Result<()> {
        let blocks = &mut self.blocks;
        self.resampler.push(samples, &mut |out| blocks.push(out))
    }

    /// Ends the audio so far; what follows starts `missing_us` later.
    pub fn gap(&mut self, missing_us: i64) -> Result<()> {
        self.finish()?;
        self.blocks.position += (missing_us * i64::from(SAMPLE_RATE) + 500_000) / 1_000_000;
        self.blocks.gap = true;
        Ok(())
    }

    /// The source's sample rate changed.
    pub fn set_rate(&mut self, rate: u32) -> Result<()> {
        let blocks = &mut self.blocks;
        self.resampler.finish(&mut |out| blocks.push(out))?;
        self.resampler = Resampler::new(rate)?;
        Ok(())
    }

    /// Writes everything pushed so far.
    pub fn finish(&mut self) -> Result<()> {
        let blocks = &mut self.blocks;
        self.resampler.finish(&mut |out| blocks.push(out))?;
        blocks.flush()
    }

    pub fn end_us(&self) -> i64 {
        frames_to_us(self.blocks.position)
    }
}

impl Blocks {
    fn push(&mut self, mut samples: &[f32]) -> Result<()> {
        while !samples.is_empty() {
            let (now, later) =
                samples.split_at(samples.len().min(BLOCK_FRAMES - self.samples.len()));
            self.samples.extend(now.iter().map(|&s| to_i16(s)));
            self.position += now.len() as i64;
            samples = later;
            if self.samples.len() == BLOCK_FRAMES {
                self.flush()?;
            }
        }
        Ok(())
    }

    fn flush(&mut self) -> Result<()> {
        if self.samples.is_empty() {
            return Ok(());
        }
        let samples = std::mem::replace(&mut self.samples, buffer());
        let block = PcmBlock {
            start_us: frames_to_us(self.position - samples.len() as i64),
            end_us: frames_to_us(self.position),
            gap_before: std::mem::take(&mut self.gap),
            samples,
        };
        self.writer.write(block)
    }
}

/// Never grows, so no unwiped copy is left behind.
fn buffer() -> Zeroizing<Vec<i16>> {
    Zeroizing::new(Vec::with_capacity(BLOCK_FRAMES))
}
