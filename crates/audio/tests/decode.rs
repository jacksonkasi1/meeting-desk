//! Importing files through the public API.

use std::{
    f64::consts::TAU,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use md_audio::decode_file;
use md_types::{AppError, BlockWriter, CancelToken, ErrorCode, PcmBlock, Result};

#[derive(Default)]
struct Track {
    samples: Vec<i16>,
    spans: Vec<(i64, i64, bool)>,
}

#[derive(Clone, Default)]
struct Memory(Arc<Mutex<Track>>);

impl BlockWriter for Memory {
    fn write(&mut self, block: PcmBlock) -> Result<()> {
        assert!(block.samples.len() <= 160_000);
        let mut track = self.0.lock().unwrap();
        track.samples.extend_from_slice(&block.samples);
        track
            .spans
            .push((block.start_us, block.end_us, block.gap_before));
        Ok(())
    }
}

struct Decoded {
    duration_ms: i64,
    tracks: Vec<Track>,
    progress: Vec<f32>,
}

fn decode(path: &Path, separate: bool) -> Result<Decoded> {
    let mut writers: Vec<Memory> = vec![];
    let mut progress = vec![];
    let duration_ms = decode_file(
        path,
        separate,
        |count| {
            writers = (0..count).map(|_| Memory::default()).collect();
            Ok(writers.iter().map(|w| Box::new(w.clone()) as _).collect())
        },
        |p| progress.push(p),
        &CancelToken::default(),
    )?;
    let tracks = writers
        .iter()
        .map(|w| std::mem::take(&mut *w.0.lock().unwrap()))
        .collect();
    assert!(progress.windows(2).all(|w| w[0] <= w[1]));
    assert_eq!(progress.last(), Some(&1.0));
    Ok(Decoded {
        duration_ms,
        tracks,
        progress,
    })
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

/// A file in a private directory that is removed with it.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str, bytes: &[u8]) -> Self {
        let dir = std::env::temp_dir().join(format!("md-audio-{}-{name}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(name), bytes).unwrap();
        Self(dir.join(name))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(self.0.parent().unwrap());
    }
}

/// 16-bit WAV of one tone per channel.
fn wav(rate: u32, tones: &[f64], frames: usize) -> Vec<u8> {
    let data = frames * tones.len() * 2;
    let mut out = b"RIFF".to_vec();
    out.extend((36 + data as u32).to_le_bytes());
    out.extend(b"WAVEfmt \x10\0\0\0\x01\0");
    out.extend((tones.len() as u16).to_le_bytes());
    out.extend(rate.to_le_bytes());
    out.extend((rate * tones.len() as u32 * 2).to_le_bytes());
    out.extend((tones.len() as u16 * 2).to_le_bytes());
    out.extend(b"\x10\0data");
    out.extend((data as u32).to_le_bytes());
    for i in 0..frames {
        for hz in tones {
            let s = 12_000.0 * (TAU * hz * i as f64 / f64::from(rate)).sin();
            out.extend((s as i16).to_le_bytes());
        }
    }
    out
}

/// Amplitude of one frequency.
fn strength(samples: &[i16], hz: f64) -> f64 {
    let (mut re, mut im) = (0.0, 0.0);
    for (i, &s) in samples.iter().enumerate() {
        let (sin, cos) = (TAU * hz * i as f64 / 16_000.0).sin_cos();
        re += f64::from(s) * cos;
        im += f64::from(s) * sin;
    }
    2.0 * re.hypot(im) / samples.len() as f64
}

/// Correlation with a sine that starts at the beginning of the file: 1 only
/// when both frequency and alignment are right.
fn aligned(samples: &[i16], hz: f64) -> f64 {
    let (mut dot, mut energy) = (0.0, 0.0);
    for (i, &s) in samples.iter().enumerate() {
        let expected = (TAU * hz * i as f64 / 16_000.0).sin();
        dot += f64::from(s) * expected;
        energy += f64::from(s) * f64::from(s);
    }
    dot / (energy * samples.len() as f64 / 2.0).sqrt()
}

#[test]
fn wav_rates_channels_and_durations() {
    for (rate, tones, frames) in [
        (8_000, vec![300.0], 20_000),
        (16_000, vec![300.0], 16_000 * 25),
        (44_100, vec![440.0, 1_000.0], 44_100 * 3 + 123),
        (48_000, vec![440.0, 1_000.0, 2_000.0, 3_000.0], 48_000),
    ] {
        let file = Scratch::new(&format!("tones-{rate}.wav"), &wav(rate, &tones, frames));
        let before = fs::read(&file.0).unwrap();
        let got = decode(&file.0, true).unwrap();
        assert_eq!(got.tracks.len(), tones.len());
        let exact_ms = frames as f64 * 1_000.0 / f64::from(rate);
        assert!((got.duration_ms as f64 - exact_ms).abs() <= 1.0);
        for (track, hz) in got.tracks.iter().zip(&tones) {
            assert!(
                aligned(&track.samples, *hz) > 0.999,
                "{rate} Hz file, {hz} Hz tone"
            );
            assert!((strength(&track.samples, *hz) - 12_000.0).abs() < 100.0);
            assert_eq!(
                track.samples.len() as i64 * 125 / 2,
                track.spans.last().unwrap().1
            );
            let mut end = 0;
            for span in &track.spans {
                assert_eq!((span.0, span.2), (end, false));
                end = span.1;
            }
        }
        let mixed = decode(&file.0, false).unwrap();
        assert_eq!(mixed.tracks.len(), 1);
        let expected = 12_000.0 / tones.len() as f64;
        for hz in &tones {
            assert!((strength(&mixed.tracks[0].samples, *hz) - expected).abs() < 100.0);
        }
        assert_eq!(fs::read(&file.0).unwrap(), before, "the source changed");
    }
}

#[test]
fn compressed_formats_keep_time_and_channels() {
    // Three seconds: 440 Hz left, 1 kHz right.
    for name in ["tone.flac", "tone_alac.m4a", "tone_aac.m4a"] {
        let got = decode(&fixture(name), true).unwrap();
        assert!(
            (got.duration_ms - 3_000).abs() <= 1,
            "{name}: {} ms",
            got.duration_ms
        );
        assert!(aligned(&got.tracks[0].samples, 440.0) > 0.99, "{name} left");
        assert!(
            aligned(&got.tracks[1].samples, 1_000.0) > 0.99,
            "{name} right"
        );
        assert!(
            got.tracks.iter().all(|t| t.spans.iter().all(|s| !s.2)),
            "{name} gap"
        );
    }
}

/// One second of 440 Hz beside a picture track, written by macOS.
#[test]
fn the_sound_of_a_video_is_read() {
    for name in ["video.mov", "video.m4v"] {
        let video = decode(&fixture(name), false).unwrap();
        assert!(
            (980..=1100).contains(&video.duration_ms),
            "{name}: {}",
            video.duration_ms
        );
        let samples = &video.tracks[0].samples;
        assert!(strength(&samples[2_000..14_000], 440.0) > 9_000.0, "{name}");
    }
}

#[test]
fn aiff_is_read() {
    let tone: Vec<i16> = (0..16_000)
        .map(|i| (12_000.0 * (TAU * 440.0 * f64::from(i) / 16_000.0).sin()) as i16)
        .collect();
    let data = tone.len() as u32 * 2;
    let mut file = b"FORM".to_vec();
    file.extend((46 + data).to_be_bytes());
    file.extend(b"AIFFCOMM\0\0\0\x12\0\x01");
    file.extend((tone.len() as u32).to_be_bytes());
    // 16 bits, and 16,000 as an 80-bit number.
    file.extend(b"\0\x10\x40\x0c\xfa\0\0\0\0\0\0\0SSND");
    file.extend((data + 8).to_be_bytes());
    file.extend([0; 8]);
    file.extend(tone.iter().flat_map(|s| s.to_be_bytes()));
    for name in ["tone.aiff", "tone.aif"] {
        let sound = decode(&Scratch::new(name, &file).0, false).unwrap();
        assert_eq!(sound.duration_ms, 1000);
        assert!(strength(&sound.tracks[0].samples, 440.0) > 11_000.0);
    }
}

#[test]
fn he_aac_keeps_its_duration() {
    let got = decode(&fixture("tone_heaac.m4a"), false).unwrap();
    // The bandwidth extension is not decoded, so only the lower half is heard.
    assert!(
        (got.duration_ms - 3_000).abs() <= 1,
        "{} ms",
        got.duration_ms
    );
    assert!(strength(&got.tracks[0].samples, 440.0) > 4_000.0);
}

/// Constant-bitrate MPEG-1 layer III, 44.1 kHz mono, made by hand because
/// macOS has no MP3 encoder. Every granule carries the MDCT line around 440 Hz.
fn mp3(frames: usize) -> Vec<u8> {
    let mut out = Vec::new();
    for frame in 0..frames {
        let mut bits = String::new();
        let mut put = |value: u32, width: usize| bits.push_str(&format!("{value:0width$b}"));
        // Header: MPEG-1 layer III, no CRC, 128 kbit/s, 44.1 kHz, mono.
        put(0xFFFB_90C0, 32);
        put(0, 9 + 5 + 4);
        for _ in 0..2 {
            put(9, 12); // part2_3_length: the Huffman bits below
            put(6, 9); // big_values: six pairs
            put(195, 8); // global gain
            put(0, 4 + 1); // no scale factors, long blocks
            put(0b00001_00001_00001, 15); // Huffman table 1 throughout
            put(0, 4 + 3 + 3);
        }
        for granule in 0..2 {
            // Five (0,0) pairs, then (0,1) with a sign that keeps the phase
            // turning a quarter per granule.
            let sign = u32::from(matches!((frame * 2 + granule) % 4, 1 | 2));
            put(0b1111_1001, 8);
            put(sign, 1);
        }
        let start = out.len();
        out.extend(bits.as_bytes().chunks(8).map(|byte| {
            byte.iter()
                .enumerate()
                .fold(0u8, |b, (i, c)| b | (c - b'0') << (7 - i))
        }));
        out.resize(start + 417, 0);
    }
    out
}

#[test]
fn mp3_keeps_time_and_pitch() {
    let file = Scratch::new("tone.mp3", &mp3(200));
    let got = decode(&file.0, false).unwrap();
    let exact_ms = 200.0 * 1_152.0 / 44.1;
    assert!(
        (got.duration_ms as f64 - exact_ms).abs() <= 1.0,
        "{} ms",
        got.duration_ms
    );
    let samples = &got.tracks[0].samples;
    let peak = (300..700).max_by(|&a, &b| {
        strength(samples, f64::from(a)).total_cmp(&strength(samples, f64::from(b)))
    });
    // A lone MDCT line spreads over its neighbours, 38 Hz either side.
    assert!(
        (peak.unwrap() - 440i32).abs() < 60,
        "strongest at {peak:?} Hz"
    );
}

#[test]
fn damage_inside_a_file_becomes_a_gap_and_time_stays_true() {
    let mut bytes = fs::read(fixture("tone.flac")).unwrap();
    let middle = bytes.len() / 2;
    bytes[middle..middle + 6_000].fill(0x55);
    let file = Scratch::new("damaged.flac", &bytes);
    let got = decode(&file.0, false).unwrap();
    let track = &got.tracks[0];
    assert_eq!(
        track.spans.iter().filter(|s| s.2).count(),
        1,
        "{:?}",
        track.spans
    );
    assert!(
        (got.duration_ms - 3_000).abs() <= 2,
        "{} ms",
        got.duration_ms
    );
    // The audio after the gap is still where it belongs.
    let (start, end, _) = *track.spans.last().unwrap();
    let tail = &track.samples[track.samples.len() - ((end - start) * 2 / 125) as usize..];
    let whole = decode(&fixture("tone.flac"), false).unwrap();
    let from = (start * 2 / 125) as usize;
    let (mut dot, mut a, mut b) = (0.0, 0.0, 0.0);
    for (x, y) in tail.iter().zip(&whole.tracks[0].samples[from..]).skip(200) {
        let (x, y) = (f64::from(*x), f64::from(*y));
        dot += x * y;
        a += x * x;
        b += y * y;
    }
    let alike = dot / (a * b).sqrt();
    // One sample of misalignment costs about 0.05.
    assert!(alike > 0.9, "the tail does not line up: {alike}");
}

#[test]
fn a_file_cut_short_keeps_what_it_has() {
    let bytes = wav(16_000, &[300.0], 32_000);
    let file = Scratch::new("short.wav", &bytes[..44 + 32_000]);
    let got = decode(&file.0, false).unwrap();
    assert!(
        (got.duration_ms - 1_000).abs() <= 80,
        "{} ms",
        got.duration_ms
    );
}

#[test]
fn unusable_files_are_explained_before_any_writer_is_made() {
    let refuse = |path: &Path| {
        let result = decode_file(
            path,
            false,
            |_| panic!("writers were requested"),
            |_| {},
            &CancelToken::default(),
        );
        let error = result.unwrap_err();
        assert!(!error.to_string().contains("md-audio"), "a path leaked");
        error
    };
    let text = Scratch::new("notes.mp3", "Not audio at all. ".repeat(500).as_bytes());
    let empty = Scratch::new("empty.wav", b"");
    assert!(matches!(
        refuse(&text.0).code,
        ErrorCode::InvalidInput | ErrorCode::AudioCorrupted
    ));
    assert_eq!(refuse(&empty.0).code, ErrorCode::InvalidInput);
    assert_eq!(
        refuse(Path::new("/nonexistent/md-audio.wav")).code,
        ErrorCode::NotFound
    );
    assert_eq!(refuse(&std::env::temp_dir()).code, ErrorCode::InvalidInput);
}

#[test]
fn progress_is_measured_and_cancelling_stops() {
    let file = Scratch::new("long.wav", &wav(16_000, &[300.0], 16_000 * 60));
    let got = decode(&file.0, false).unwrap();
    assert!(got.progress.len() > 10);
    assert!(got.progress[got.progress.len() / 2] < 0.8);

    let cancel = CancelToken::default();
    let mut last = 0.0;
    let result = decode_file(
        &file.0,
        false,
        |_| Ok(vec![Box::new(Memory::default())]),
        |p| {
            last = p;
            if p > 0.3 {
                cancel.cancel();
            }
        },
        &cancel,
    );
    assert_eq!(result.unwrap_err().code, ErrorCode::Cancelled);
    assert!(last < 0.5);
}

#[test]
fn a_write_error_ends_the_import() {
    struct Full;
    impl BlockWriter for Full {
        fn write(&mut self, _: PcmBlock) -> Result<()> {
            Err(AppError::new(ErrorCode::DiskFull, "full"))
        }
    }
    let result = decode_file(
        &fixture("tone.flac"),
        false,
        |_| Ok(vec![Box::new(Full)]),
        |_| {},
        &CancelToken::default(),
    );
    assert_eq!(result.unwrap_err().code, ErrorCode::DiskFull);
}
