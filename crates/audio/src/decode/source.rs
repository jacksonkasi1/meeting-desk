//! Reads audio packets from a file. The file is opened read-only.

use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};

use md_types::{AppError, ErrorCode, Result};
use symphonia::core::{
    audio::{AudioBuffer, AudioBufferRef, Signal},
    codecs::{Decoder, DecoderOptions, CODEC_TYPE_AAC, CODEC_TYPE_NULL},
    errors::Error,
    formats::{FormatOptions, FormatReader},
    io::{MediaSource, MediaSourceStream},
    meta::MetadataOptions,
    probe::Hint,
    units::TimeBase,
};
use zeroize::Zeroize;

/// A jump in packet times beyond this is missing audio, not rounding.
const JUMP_US: i64 = 100_000;

/// What the next packet held.
pub enum Packet<'a> {
    Audio(&'a AudioBuffer<f32>),
    /// Audio of this length is missing or unreadable.
    Gap(i64),
    End,
}

pub struct Source {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track: u32,
    time_base: Option<TimeBase>,
    /// Expected time of the next packet.
    next_us: Option<i64>,
    /// Encoder padding still to remove, for containers that only note it in
    /// a tag.
    trim: Option<Trim>,
    buffer: Option<AudioBuffer<f32>>,
    /// A packet decoded while a gap had to be reported first.
    held: bool,
    read: Arc<AtomicU64>,
    size: u64,
}

struct Trim {
    skip: u64,
    keep: u64,
}

impl Source {
    pub fn open(path: &Path) -> Result<Self> {
        let file = File::open(path).map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => {
                AppError::new(ErrorCode::NotFound, "The audio file no longer exists.")
            }
            _ => AppError::new(
                ErrorCode::InvalidInput,
                "The audio file could not be opened.",
            )
            .with_action("Check that you have permission to read it."),
        })?;
        let metadata = file.metadata().map_err(|_| unreadable())?;
        if !metadata.is_file() {
            return Err(unsupported());
        }
        let size = metadata.len();
        if size == 0 {
            return Err(AppError::new(
                ErrorCode::InvalidInput,
                "The audio file is empty.",
            ));
        }

        let read = Arc::new(AtomicU64::new(0));
        let counted = Counted {
            file,
            size,
            read: Arc::clone(&read),
        };
        let mut hint = Hint::new();
        if let Some(extension) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(extension);
        }
        let options = FormatOptions {
            enable_gapless: true,
            ..FormatOptions::default()
        };
        let mut format = symphonia::default::get_probe()
            .format(
                &hint,
                MediaSourceStream::new(Box::new(counted), Default::default()),
                &options,
                &MetadataOptions::default(),
            )
            .map_err(|_| unsupported())?
            .format;

        let found = format.tracks().iter().find_map(|track| {
            let params = &track.codec_params;
            if params.codec == CODEC_TYPE_NULL {
                return None;
            }
            let decoder = symphonia::default::get_codecs()
                .make(params, &DecoderOptions::default())
                .ok()?;
            Some((track.id, params.clone(), decoder))
        });
        let (track, params, decoder) = found.ok_or_else(unsupported)?;
        let trim = if params.codec == CODEC_TYPE_AAC {
            itunes_trim(&mut *format)
        } else {
            None
        };
        Ok(Self {
            format,
            decoder,
            track,
            time_base: params.time_base,
            next_us: None,
            trim,
            buffer: None,
            held: false,
            read,
            size,
        })
    }

    /// Share of the file read so far.
    pub fn progress(&self) -> f32 {
        (self.read.load(Ordering::Relaxed) as f64 / self.size as f64).min(1.0) as f32
    }

    pub fn next(&mut self) -> Result<Packet<'_>> {
        if std::mem::take(&mut self.held) {
            return Ok(self.buffer.as_ref().map_or(Packet::End, Packet::Audio));
        }
        loop {
            let packet = match self.format.next_packet() {
                Ok(packet) if packet.track_id() == self.track => packet,
                Ok(_) => continue,
                // How symphonia reports the end, and also a file cut short.
                Err(Error::IoError(e)) if e.kind() == io::ErrorKind::UnexpectedEof => {
                    return Ok(Packet::End);
                }
                Err(Error::ResetRequired) => {
                    log::warn!("a chained audio file was read up to its first change");
                    return Ok(Packet::End);
                }
                Err(Error::IoError(_)) => return Err(unreadable()),
                Err(_) => return Err(corrupted()),
            };

            let missing = self.missing_before(packet.ts, packet.dur);
            let decoded = match self.decoder.decode(&packet) {
                Ok(decoded) => decoded,
                Err(Error::DecodeError(_) | Error::IoError(_)) => {
                    let lost = self.micros(packet.dur).unwrap_or(0);
                    return Ok(Packet::Gap(missing + lost));
                }
                Err(_) => return Err(corrupted()),
            };
            if decoded.frames() == 0 {
                continue;
            }
            store(&mut self.buffer, &decoded);
            if let (Some(trim), Some(buffer)) = (&mut self.trim, &mut self.buffer) {
                trim.apply(buffer);
                if buffer.frames() == 0 {
                    continue;
                }
            }
            if missing > 0 {
                self.held = true;
                return Ok(Packet::Gap(missing));
            }
            return Ok(self.buffer.as_ref().map_or(Packet::End, Packet::Audio));
        }
    }

    /// Time the container says was skipped before this packet.
    fn missing_before(&mut self, ts: u64, duration: u64) -> i64 {
        let (Some(start), Some(length)) = (self.micros(ts), self.micros(duration)) else {
            return 0;
        };
        let missing = self.next_us.map_or(0, |next| start - next);
        self.next_us = Some(start + length);
        if missing > JUMP_US {
            missing
        } else {
            0
        }
    }

    fn micros(&self, ts: u64) -> Option<i64> {
        let base = self.time_base?;
        i64::try_from(u128::from(ts) * u128::from(base.numer) * 1_000_000 / u128::from(base.denom))
            .ok()
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        if let Some(buffer) = &mut self.buffer {
            wipe(buffer);
        }
    }
}

/// Converts to float, reusing the buffer while the format stays the same.
fn store(buffer: &mut Option<AudioBuffer<f32>>, decoded: &AudioBufferRef<'_>) {
    let fits = buffer
        .as_ref()
        .is_some_and(|b| b.spec() == decoded.spec() && b.capacity() == decoded.capacity());
    if !fits {
        if let Some(old) = buffer {
            wipe(old);
        }
        *buffer = Some(decoded.make_equivalent());
    }
    if let Some(buffer) = buffer {
        decoded.convert(buffer);
    }
}

fn wipe(buffer: &mut AudioBuffer<f32>) {
    buffer.clear();
    buffer.render_reserved(None);
    for channel in 0..buffer.spec().channels.count() {
        buffer.chan_mut(channel).zeroize();
    }
}

impl Trim {
    fn apply(&mut self, buffer: &mut AudioBuffer<f32>) {
        let frames = buffer.frames() as u64;
        let start = self.skip.min(frames);
        self.skip -= start;
        let kept = (frames - start).min(self.keep);
        self.keep -= kept;
        buffer.trim(start as usize, (frames - start - kept) as usize);
    }
}

/// AAC encoders add silence at both ends. iTunes and Apple's encoders record
/// how much in this tag: " 00000000 <delay> <padding> <frames> ...", in hex.
fn itunes_trim(format: &mut dyn FormatReader) -> Option<Trim> {
    let metadata = format.metadata();
    let tag = metadata
        .current()?
        .tags()
        .iter()
        .find(|t| t.key.ends_with("iTunSMPB"))?;
    let value = tag.value.to_string();
    let mut fields = value
        .split_whitespace()
        .skip(1)
        .map(|f| u64::from_str_radix(f, 16));
    let skip = fields.next()?.ok()?;
    let _padding = fields.next()?.ok()?;
    let keep = fields.next()?.ok()?;
    // Anything else is not a plausible encoder delay.
    (skip < 10_000 && keep > 0).then_some(Trim { skip, keep })
}

/// Counts how far the file has been read, for progress.
struct Counted {
    file: File,
    size: u64,
    read: Arc<AtomicU64>,
}

impl Read for Counted {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let count = self.file.read(buffer)?;
        self.read.fetch_add(count as u64, Ordering::Relaxed);
        Ok(count)
    }
}

impl Seek for Counted {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let position = self.file.seek(to)?;
        self.read.store(position, Ordering::Relaxed);
        Ok(position)
    }
}

impl MediaSource for Counted {
    fn is_seekable(&self) -> bool {
        true
    }
    fn byte_len(&self) -> Option<u64> {
        Some(self.size)
    }
}

pub fn unsupported() -> AppError {
    AppError::new(
        ErrorCode::InvalidInput,
        "This file is not a supported audio file.",
    )
    .with_action("Choose a WAV, MP3, M4A or FLAC file.")
}

pub fn corrupted() -> AppError {
    AppError::new(
        ErrorCode::AudioCorrupted,
        "This audio file is damaged and cannot be read.",
    )
    .with_action("Try exporting the recording again from the original application.")
}

fn unreadable() -> AppError {
    AppError::new(
        ErrorCode::StorageUnavailable,
        "The audio file could not be read.",
    )
    .with_action("Check that its disk is still connected.")
}
