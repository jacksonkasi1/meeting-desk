//! Sample-addressed view of one track's encrypted blocks. Holds at most one
//! decrypted block, so memory does not depend on meeting length.

use md_types::{Result, SAMPLE_RATE};
use zeroize::Zeroizing;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Block {
    pub seq: u64,
    pub start_us: i64,
    pub end_us: i64,
    pub samples: usize,
    pub gap_before: bool,
}

type Loader<'a> = Box<dyn FnMut(u64) -> Result<Zeroizing<Vec<i16>>> + 'a>;

pub struct TrackReader<'a> {
    blocks: Vec<Block>,
    /// Track sample index at which each block starts.
    offsets: Vec<usize>,
    total: usize,
    load: Loader<'a>,
    cached: Option<(usize, Zeroizing<Vec<i16>>)>,
}

impl<'a> TrackReader<'a> {
    pub fn new(
        blocks: Vec<Block>,
        load: impl FnMut(u64) -> Result<Zeroizing<Vec<i16>>> + 'a,
    ) -> Self {
        let mut total = 0;
        let offsets = blocks
            .iter()
            .map(|b| {
                let at = total;
                total += b.samples;
                at
            })
            .collect();
        Self {
            blocks,
            offsets,
            total,
            load: Box::new(load),
            cached: None,
        }
    }

    pub fn total_samples(&self) -> usize {
        self.total
    }

    /// Sample ranges with no missing audio inside.
    pub fn runs(&self) -> Vec<(usize, usize)> {
        let mut runs: Vec<(usize, usize)> = Vec::new();
        for (block, &start) in self.blocks.iter().zip(&self.offsets) {
            let end = start + block.samples;
            match runs.last_mut() {
                Some(last) if !block.gap_before => last.1 = end,
                _ => runs.push((start, end)),
            }
        }
        runs.retain(|r| r.1 > r.0);
        runs
    }

    /// Timeline positions, in ms, where audio is missing.
    pub fn gaps_ms(&self) -> Vec<(i64, i64)> {
        self.blocks
            .windows(2)
            .filter(|w| w[1].gap_before)
            .map(|w| (w[0].end_us / 1000, w[1].start_us / 1000))
            .collect()
    }

    pub fn read(&mut self, start: usize, end: usize) -> Result<Zeroizing<Vec<i16>>> {
        let end = end.min(self.total);
        let mut out = Zeroizing::new(Vec::with_capacity(end.saturating_sub(start)));
        let mut at = start;
        while at < end {
            let i = self.block_at(at);
            if self.cached.as_ref().map(|c| c.0) != Some(i) {
                self.cached = Some((i, (self.load)(self.blocks[i].seq)?));
            }
            let data = &self.cached.as_ref().expect("just cached").1;
            let from = at - self.offsets[i];
            let to = (end - self.offsets[i]).min(data.len());
            if to <= from {
                break;
            }
            out.extend_from_slice(&data[from..to]);
            at += to - from;
        }
        Ok(out)
    }

    /// Meeting time of a track sample, following the block's own clock.
    pub fn timeline_ms(&self, sample: usize) -> i64 {
        if self.blocks.is_empty() {
            return 0;
        }
        self.within(self.block_at(sample), sample)
    }

    fn within(&self, i: usize, sample: usize) -> i64 {
        let b = &self.blocks[i];
        let within = (sample - self.offsets[i]).min(b.samples) as i64;
        let span = b.end_us - b.start_us;
        (b.start_us + span * within / (b.samples as i64).max(1)) / 1000
    }

    /// Meeting time at which audio ending before `sample` stops. Unlike
    /// `timeline_ms`, it never jumps across a gap that follows.
    pub fn end_ms(&self, sample: usize) -> i64 {
        if self.blocks.is_empty() || sample == 0 {
            return self.timeline_ms(sample);
        }
        self.within(self.block_at(sample - 1), sample)
    }

    /// Track samples covering a stretch of meeting time.
    pub fn samples_for(&self, start_ms: i64, end_ms: i64) -> (usize, usize) {
        (self.sample_at(start_ms), self.sample_at(end_ms))
    }

    fn sample_at(&self, ms: i64) -> usize {
        let us = ms * 1000;
        let i = self.blocks.partition_point(|b| b.end_us <= us);
        let Some(b) = self.blocks.get(i) else {
            return self.total;
        };
        if us <= b.start_us {
            return self.offsets[i];
        }
        let span = (b.end_us - b.start_us).max(1);
        self.offsets[i] + ((us - b.start_us) * b.samples as i64 / span) as usize
    }

    fn block_at(&self, sample: usize) -> usize {
        self.offsets
            .partition_point(|&o| o <= sample)
            .saturating_sub(1)
            .min(self.blocks.len() - 1)
    }
}

pub fn ms_to_samples(ms: i64) -> usize {
    (ms.max(0) as usize) * SAMPLE_RATE as usize / 1000
}

pub fn samples_to_ms(samples: usize) -> i64 {
    samples as i64 * 1000 / SAMPLE_RATE as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(seq: u64, start_ms: i64, end_ms: i64, samples: usize, gap: bool) -> Block {
        Block {
            seq,
            start_us: start_ms * 1000,
            end_us: end_ms * 1000,
            samples,
            gap_before: gap,
        }
    }

    fn reader() -> TrackReader<'static> {
        TrackReader::new(
            vec![
                block(0, 0, 1000, 16_000, false),
                // Slow device clock: 16 000 samples took 1 010 ms.
                block(1, 1000, 2010, 16_000, false),
                block(2, 5000, 6000, 16_000, true),
            ],
            |seq| Ok(Zeroizing::new(vec![seq as i16; 16_000])),
        )
    }

    #[test]
    fn reads_across_blocks() {
        let pcm = reader().read(15_999, 32_001).unwrap();
        assert_eq!(pcm.len(), 16_002);
        assert_eq!((pcm[0], pcm[1], pcm[16_001]), (0, 1, 2));
    }

    #[test]
    fn splits_runs_at_gaps_and_maps_time() {
        let r = reader();
        assert_eq!(r.runs(), vec![(0, 32_000), (32_000, 48_000)]);
        assert_eq!(r.gaps_ms(), vec![(2010, 5000)]);
        assert_eq!(r.timeline_ms(24_000), 1505);
        assert_eq!(r.timeline_ms(32_000), 5000);
        assert!(r.end_ms(32_000) < 2100, "does not reach across the gap");
        assert_eq!(r.end_ms(0), r.timeline_ms(0));
        assert_eq!(r.samples_for(1505, 5500), (24_000, 40_000));
        assert_eq!(r.samples_for(3000, 4000), (32_000, 32_000));
    }
}
