//! Streaming resampling of one channel to the pipeline rate, with the
//! resampler's delay removed and an exact output length.

use rubato::{
    audioadapter_buffers::direct::SequentialSlice, Fft, FixedSync, Indexing, Resampler as _,
    WindowFunction,
};
use zeroize::{Zeroize, Zeroizing};

use md_types::{AppError, ErrorCode, Result, SAMPLE_RATE};

/// Smallest block; longer blocks filter more sharply.
const LEAST_BLOCK: usize = 1024;

pub struct Resampler {
    /// None when the source already has the pipeline rate.
    fft: Option<Fft<f32>>,
    /// Input frames per block.
    block: usize,
    rate: u64,
    input: Zeroizing<Vec<f32>>,
    output: Zeroizing<Vec<f32>>,
    /// Leading output that is only the filter's delay.
    skip: usize,
    frames_in: u64,
    frames_out: u64,
}

impl Resampler {
    pub fn new(rate: u32) -> Result<Self> {
        let block = block_size(rate);
        let fft = (rate != SAMPLE_RATE)
            .then(|| {
                Fft::<f32>::new_custom(
                    rate as usize,
                    SAMPLE_RATE as usize,
                    block,
                    1,
                    1,
                    WindowFunction::BlackmanHarris2,
                    FixedSync::Input,
                )
            })
            .transpose()
            .map_err(|_| {
                AppError::new(
                    ErrorCode::InvalidInput,
                    "This file's sample rate is not supported.",
                )
            })?;
        let output = vec![0.0; fft.as_ref().map_or(0, |f| f.output_frames_max())];
        Ok(Self {
            skip: fft.as_ref().map_or(0, |f| f.output_delay()),
            fft,
            block,
            rate: rate.into(),
            input: Zeroizing::new(Vec::with_capacity(block)),
            output: Zeroizing::new(output),
            frames_in: 0,
            frames_out: 0,
        })
    }

    pub fn push(
        &mut self,
        mut samples: &[f32],
        emit: &mut impl FnMut(&[f32]) -> Result<()>,
    ) -> Result<()> {
        self.frames_in += samples.len() as u64;
        if self.fft.is_none() {
            self.frames_out += samples.len() as u64;
            return emit(samples);
        }
        while !samples.is_empty() {
            let (now, later) = samples.split_at(samples.len().min(self.block - self.input.len()));
            self.input.extend_from_slice(now);
            samples = later;
            if self.input.len() == self.block {
                self.process(u64::MAX, emit)?;
            }
        }
        Ok(())
    }

    /// Emits the tail, so that the output lasts exactly as long as the input,
    /// and gets ready for unrelated audio.
    pub fn finish(&mut self, emit: &mut impl FnMut(&[f32]) -> Result<()>) -> Result<()> {
        if self.fft.is_some() {
            let target = (self.frames_in * u64::from(SAMPLE_RATE) + self.rate / 2) / self.rate;
            while self.frames_out < target {
                self.process(target - self.frames_out, emit)?;
            }
        }
        if let Some(fft) = &mut self.fft {
            fft.reset();
            self.skip = fft.output_delay();
        }
        self.input.zeroize();
        self.output.fill(0.0);
        self.frames_in = 0;
        self.frames_out = 0;
        Ok(())
    }

    /// Runs one block, padding a short input with silence.
    fn process(&mut self, limit: u64, emit: &mut impl FnMut(&[f32]) -> Result<()>) -> Result<()> {
        let failed = || AppError::internal("Resampling failed.");
        let Some(fft) = &mut self.fft else {
            return Ok(());
        };
        let have = self.input.len();
        self.input.resize(self.block, 0.0);
        let room = self.output.len();
        let input = SequentialSlice::new(&self.input[..], 1, self.block).map_err(|_| failed())?;
        let mut output =
            SequentialSlice::new_mut(&mut self.output[..], 1, room).map_err(|_| failed())?;
        let indexing = Indexing::new().partial_len(have);
        let (_, made) = fft
            .process_into_buffer(&input, &mut output, Some(&indexing))
            .map_err(|_| failed())?;
        self.input.zeroize();

        let skipped = self.skip.min(made);
        self.skip -= skipped;
        let end = made.min(skipped + limit.min(made as u64) as usize);
        self.frames_out += (end - skipped) as u64;
        emit(&self.output[skipped..end])
    }
}

/// An even multiple of the shortest block the two rates share. With an odd
/// one the filter's delay is half an input sample away from the reported one.
fn block_size(rate: u32) -> usize {
    let (mut a, mut b) = (rate as usize, SAMPLE_RATE as usize);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    let pair = 2 * (rate as usize / a.max(1)).max(1);
    LEAST_BLOCK.div_ceil(pair) * pair
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resample(rate: u32, input: &[f32], packet: usize) -> Vec<f32> {
        let mut out = Vec::new();
        let mut keep = |s: &[f32]| {
            out.extend_from_slice(s);
            Ok(())
        };
        let mut r = Resampler::new(rate).unwrap();
        for part in input.chunks(packet) {
            r.push(part, &mut keep).unwrap();
        }
        r.finish(&mut keep).unwrap();
        out
    }

    #[test]
    fn tones_keep_their_length_phase_and_level() {
        for rate in [
            8_000, 11_025, 16_000, 22_050, 32_000, 44_100, 48_000, 96_000,
        ] {
            let hz = 1_000.0;
            let wave = |i: usize, rate: u32| {
                0.5 * (std::f64::consts::TAU * hz * i as f64 / f64::from(rate)).sin()
            };
            let frames = rate as usize * 3 + 137;
            let input: Vec<f32> = (0..frames).map(|i| wave(i, rate) as f32).collect();
            let out = resample(rate, &input, 777);
            let expected = frames as f64 * 16_000.0 / f64::from(rate);
            assert!(
                (out.len() as f64 - expected).abs() <= 0.5,
                "{rate}: {} frames",
                out.len()
            );
            // Compared sample by sample: any frequency, delay or level error shows.
            let worst = (1_000..out.len() - 1_000)
                .map(|i| (f64::from(out[i]) - wave(i, 16_000)).abs())
                .fold(0.0, f64::max);
            assert!(worst < 0.002, "{rate} Hz is off by {worst}");
        }
    }

    #[test]
    fn frequencies_above_the_new_range_are_removed() {
        let input: Vec<f32> = (0..96_000)
            .map(|i| (std::f64::consts::TAU * 11_000.0 * f64::from(i) / 48_000.0).sin() as f32)
            .collect();
        let out = resample(48_000, &input, 4_096);
        // The tone's abrupt ends are audible in any band; its body is not.
        let peak = out[1_000..out.len() - 1_000]
            .iter()
            .fold(0f32, |p, s| p.max(s.abs()));
        assert!(peak < 0.0002, "aliased at {peak}");
    }
}
