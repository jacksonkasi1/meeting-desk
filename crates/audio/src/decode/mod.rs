//! Imports an audio file as pipeline blocks, one packet at a time.

mod resample;
mod source;
mod track;

use std::{
    panic::{catch_unwind, AssertUnwindSafe},
    path::Path,
};

use md_types::{AppError, BlockWriter, CancelToken, Result};
use symphonia::core::audio::{AudioBuffer, Signal};
use zeroize::Zeroizing;

use source::{Packet, Source};
use track::TrackEncoder;

/// Smallest progress change worth reporting.
const PROGRESS_STEP: f32 = 0.002;

/// Decodes `path` into 16 kHz mono blocks and returns its duration in
/// milliseconds.
///
/// `make_writers` is called once, after the first audio has decoded, with the
/// number of tracks: the file's channel count when `separate_channels`, else 1
/// for their average. It must return that many writers. A file that cannot be
/// decoded at all fails before the call. `progress` receives the share of the
/// file read, and 1 only when everything is written.
///
/// Unreadable passages become gaps. After an error or cancellation, blocks
/// already written are the caller's to remove.
pub fn decode_file(
    path: &Path,
    separate_channels: bool,
    make_writers: impl FnMut(u16) -> Result<Vec<Box<dyn BlockWriter>>>,
    progress: impl FnMut(f32),
    cancel: &CancelToken,
) -> Result<i64> {
    // A malformed file must not be able to take the application down.
    catch_unwind(AssertUnwindSafe(|| {
        decode(path, separate_channels, make_writers, progress, cancel)
    }))
    .unwrap_or_else(|_| Err(source::corrupted()))
}

fn decode(
    path: &Path,
    separate: bool,
    mut make_writers: impl FnMut(u16) -> Result<Vec<Box<dyn BlockWriter>>>,
    mut progress: impl FnMut(f32),
    cancel: &CancelToken,
) -> Result<i64> {
    let mut source = Source::open(path)?;
    let mut tracks: Vec<TrackEncoder> = Vec::new();
    let mut rate = 0;
    let mut early_gap = 0;
    let mut reported = 0.0;
    let mut mix = Zeroizing::new(Vec::new());

    loop {
        cancel.check()?;
        match source.next()? {
            Packet::End => break,
            Packet::Gap(missing) if tracks.is_empty() => early_gap += missing,
            Packet::Gap(missing) => {
                for track in &mut tracks {
                    track.gap(missing)?;
                }
            }
            Packet::Audio(audio) => {
                let channels = audio.spec().channels.count();
                if tracks.is_empty() {
                    rate = audio.spec().rate;
                    let count = if separate { channels } else { 1 };
                    let writers = make_writers(count as u16)?;
                    if writers.len() != count {
                        return Err(AppError::internal("Each track needs exactly one writer."));
                    }
                    for writer in writers {
                        tracks.push(TrackEncoder::new(writer, rate)?);
                    }
                    if early_gap > 0 {
                        for track in &mut tracks {
                            track.gap(early_gap)?;
                        }
                    }
                } else if audio.spec().rate != rate {
                    rate = audio.spec().rate;
                    for track in &mut tracks {
                        track.set_rate(rate)?;
                    }
                }
                if separate {
                    for (index, track) in tracks.iter_mut().enumerate() {
                        // A stream that drops to fewer channels repeats its last.
                        track.push(audio.chan(index.min(channels - 1)))?;
                    }
                } else {
                    average(audio, channels, &mut mix);
                    tracks[0].push(&mix)?;
                }
            }
        }
        let now = source.progress().min(0.999);
        if now - reported >= PROGRESS_STEP {
            reported = now;
            progress(now);
        }
    }

    if tracks.is_empty() {
        return Err(source::corrupted());
    }
    let mut end_us = 0;
    for track in &mut tracks {
        track.finish()?;
        end_us = end_us.max(track.end_us());
    }
    progress(1.0);
    Ok((end_us + 500) / 1_000)
}

fn average(audio: &AudioBuffer<f32>, channels: usize, mix: &mut Zeroizing<Vec<f32>>) {
    let frames = audio.frames();
    if frames > mix.capacity() {
        // Replaced rather than grown, so the old samples are wiped.
        *mix = Zeroizing::new(Vec::with_capacity(frames));
    }
    mix.clear();
    mix.extend_from_slice(audio.chan(0));
    for channel in 1..channels {
        for (sum, sample) in mix.iter_mut().zip(audio.chan(channel)) {
            *sum += sample;
        }
    }
    let scale = 1.0 / channels as f32;
    for sample in mix.iter_mut() {
        *sample *= scale;
    }
}
