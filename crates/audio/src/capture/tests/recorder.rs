//! The real recorder engine, driven through handy-recorder's fake backend, and
//! one hardware test.

use std::{sync::Arc, time::Duration};

use handy_recorder::{
    testing::{FakeError, FakeMic},
    Error,
};
use md_types::Result;

use super::support::*;
use crate::{
    capture::{
        mic::{self, FailureHandler, Microphone, OpenMic},
        Capture,
    },
    clock::HostClock,
    devices::app_error,
};

struct EngineMic(FakeMic);

impl Microphone for EngineMic {
    fn open(&self, on_failure: FailureHandler) -> Result<Box<dyn OpenMic>> {
        let handler = Box::new(move |error: Error| on_failure(app_error(&error)));
        let recorder = self
            .0
            .open(mic::config(None), Some(handler), Duration::from_secs(2))
            .map_err(|e| app_error(&e))?;
        Ok(Box::new(recorder))
    }
}

fn open_engine(mic: &FakeMic) -> (Capture, Arc<Tape>) {
    let mic = mic.clone();
    let capture = Capture::build(
        &[source("fake:mic", false)],
        config(),
        Arc::new(HostClock),
        quick_backoff(),
        move |_| Box::new(EngineMic(mic.clone())),
    )
    .unwrap();
    (capture, Arc::default())
}

/// Plays a 48 kHz stereo tone in real time.
fn play_tone(mic: &FakeMic, hz: f32, blocks: usize) {
    for block in 0..blocks {
        let samples: Vec<f32> = (0..480)
            .map(|i| (std::f32::consts::TAU * hz * (block * 480 + i) as f32 / 48_000.0).sin() * 0.5)
            .flat_map(|s| [s, s])
            .collect();
        // During stop the engine pauses the stream; pushing is still allowed.
        mic.push(&samples);
        std::thread::sleep(Duration::from_millis(9));
    }
}

/// Positive-going zero crossings per second.
fn frequency(samples: &[i16]) -> f64 {
    let crossings: Vec<usize> = (1..samples.len())
        .filter(|&i| samples[i - 1] < 0 && samples[i] >= 0)
        .collect();
    let span = crossings[crossings.len() - 1] - crossings[0];
    (crossings.len() - 1) as f64 * 16_000.0 / span as f64
}

#[test]
fn the_recorder_resamples_and_survives_a_lost_device() {
    let mic = FakeMic::new(48_000, 2);
    let (capture, tape) = open_engine(&mic);
    assert_eq!(capture.tracks()[0].label, "Fake Mic");
    capture
        .start(vec![Box::new(TapeWriter(Arc::clone(&tape)))])
        .unwrap();
    play_tone(&mic, 440.0, 100);

    mic.fail_next_open(FakeError::DeviceNotAvailable);
    mic.report_error(FakeError::DeviceNotAvailable);
    wait("the failure", || !capture.levels()[0].connected);
    std::thread::sleep(Duration::from_millis(300));
    wait("the reconnect", || mic.is_streaming());
    play_tone(&mic, 440.0, 100);

    // The engine needs a callback to acknowledge stop, as hardware gives.
    let report = std::thread::scope(|scope| {
        let pushing = mic.clone();
        scope.spawn(move || play_tone(&pushing, 440.0, 60));
        capture.stop().unwrap()
    });
    assert!(capture.fault().is_none());
    tape.check_timeline();
    assert_eq!(report.gaps, 1);
    let blocks = tape.blocks.lock().unwrap();
    for block in [blocks.first().unwrap(), blocks.last().unwrap()] {
        assert!(
            block.samples.len() > 8_000,
            "{} samples",
            block.samples.len()
        );
        let heard = frequency(&block.samples[1_000..]);
        assert!((heard - 440.0).abs() < 1.0, "{heard} Hz");
    }
}

#[test]
#[ignore = "needs a microphone and may show the macOS permission prompt"]
fn real_microphone_levels() {
    let device = crate::input_devices()
        .unwrap()
        .into_iter()
        .find(|d| d.is_default)
        .expect("a default microphone");
    assert_eq!(
        crate::request_mic_permission(),
        md_types::MicPermission::Granted
    );
    let capture = Capture::open(&[source(&device.id, false)]).unwrap();
    let tape = Arc::<Tape>::default();
    capture
        .start(vec![Box::new(TapeWriter(Arc::clone(&tape)))])
        .unwrap();
    for _ in 0..6 {
        std::thread::sleep(Duration::from_millis(500));
        let level = &capture.levels()[0];
        println!(
            "rms {:6.1} dB  peak {:6.1} dB  clipping {}  silent {}",
            level.rms_db, level.peak_db, level.clipping, level.silent
        );
    }
    let report = capture.stop().unwrap();
    println!("{} ms, {} gaps", report.duration_ms, report.gaps);
    assert!((2_900..4_500).contains(&report.duration_ms));
    assert!(tape.samples().len() > 40_000);
}

/// Opens the same microphone twice for a moment, as a change of its channel
/// setting does.
#[test]
#[ignore = "needs a microphone and may show the macOS permission prompt"]
fn real_microphone_switch() {
    let device = crate::input_devices()
        .unwrap()
        .into_iter()
        .find(|d| d.is_default)
        .expect("a default microphone");
    let capture = Capture::open(&[source(&device.id, false)]).unwrap();
    let mut tapes = vec![Arc::<Tape>::default()];
    capture
        .start(vec![Box::new(TapeWriter(Arc::clone(&tapes[0])))])
        .unwrap();
    std::thread::sleep(Duration::from_secs(1));
    let began = std::time::Instant::now();
    capture
        .switch(&[source(&device.id, true)], |tracks| {
            Ok(tracks
                .iter()
                .map(|_| {
                    let tape = Arc::<Tape>::default();
                    tapes.push(Arc::clone(&tape));
                    Box::new(TapeWriter(tape)) as Box<_>
                })
                .collect())
        })
        .unwrap();
    println!("switched in {:?}", began.elapsed());
    std::thread::sleep(Duration::from_secs(1));
    assert!(capture.stop().is_ok() && capture.fault().is_none());
    let old_end = tapes[0].spans().last().unwrap().1;
    for tape in &tapes[1..] {
        let start = tape.spans()[0].0;
        println!("old track ends at {old_end} us, new one starts at {start} us");
        assert!(start <= old_end, "speech was lost in between");
    }
}
