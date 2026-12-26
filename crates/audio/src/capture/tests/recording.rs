//! Behaviour of one capture: blocks, pauses, failures and channels.

use std::{
    sync::{atomic::Ordering, Arc},
    time::{Duration, Instant},
};

use md_types::{ErrorCode, TrackSource, COMPUTER_SOUND};

use super::support::*;
use crate::capture::{mic::CHUNK_FRAMES, shared::lock, Capture, CaptureConfig};

fn block_of(ms: u64) -> CaptureConfig {
    CaptureConfig {
        block: Duration::from_millis(ms),
        ..config()
    }
}

#[test]
fn blocks_have_the_configured_size_and_every_sample() {
    let mic = FakeDevice::new(1);
    let rig = open(&[(&mic, false)], config());
    rig.start();
    rig.play(&[&mic], 450, &mut Signal::default());
    let report = rig.capture.stop().unwrap();
    let tape = &rig.tapes[0];
    let sizes: Vec<usize> = lock(&tape.blocks).iter().map(|b| b.samples.len()).collect();
    assert_eq!(sizes, [160_000, 160_000, 40_000]);
    assert_counts(&tape.samples(), 0);
    tape.check_timeline();
    assert_eq!(tape.spans().last().unwrap().1, 22_500_000);
    assert_eq!(
        (report.duration_ms, report.gaps, report.dropped_frames),
        (22_500, 0, 0)
    );
    assert_eq!(rig.capture.blocks_written(), 3);
    assert_eq!(rig.capture.stop().unwrap(), report);
    assert!(rig.capture.fault().is_none());
}

#[test]
fn audio_before_the_start_is_not_recorded() {
    let mic = FakeDevice::new(1);
    let rig = open(&[(&mic, false)], config());
    let mut signal = Signal::default();
    rig.play(&[&mic], 40, &mut signal);
    assert!(rig.capture.levels()[0].peak_db > -10.0);
    // The first recorded chunk began 20 ms before the button was pressed.
    rig.clock.advance(20_000);
    rig.start();
    rig.clock.advance(30_000 - CHUNK_US);
    rig.play(&[&mic], 20, &mut signal);
    rig.capture.stop().unwrap();
    assert_counts(&rig.tapes[0].samples(), 40 * 800 + 320);
    assert_eq!(rig.tapes[0].spans()[0].0, 0);
}

#[test]
fn pauses_leave_no_time_and_no_gap() {
    let mic = FakeDevice::new(1);
    let rig = open(&[(&mic, false)], config());
    let mut signal = Signal::default();
    rig.start();
    rig.play(&[&mic], 60, &mut signal);
    rig.capture.pause();
    rig.play(&[&mic], 600, &mut signal);
    assert_eq!(rig.capture.elapsed_ms(), 3_000);
    rig.capture.resume();
    rig.play(&[&mic], 60, &mut signal);
    assert_eq!(rig.capture.elapsed_ms(), 6_000);
    let report = rig.capture.stop().unwrap();
    assert_eq!((report.duration_ms, report.gaps), (6_000, 0));
    let tape = &rig.tapes[0];
    tape.check_timeline();
    assert_eq!(
        tape.spans(),
        [(0, 3_000_000, false), (3_000_000, 6_000_000, false)]
    );
    let samples = tape.samples();
    assert_counts(&samples[..48_000], 0);
    assert_counts(&samples[48_000..], 660 * 800);
}

#[test]
fn a_pause_saves_the_partial_block() {
    let mic = FakeDevice::new(1);
    let rig = open(&[(&mic, false)], config());
    rig.start();
    rig.play(&[&mic], 20, &mut Signal::default());
    rig.capture.pause();
    wait("the partial block", || rig.capture.blocks_written() == 1);
}

#[test]
fn a_lost_microphone_resumes_the_same_track_after_a_gap() {
    let (a, b) = (FakeDevice::new(1), FakeDevice::new(1));
    let rig = open(&[(&a, false), (&b, false)], config());
    let mut signal = Signal::default();
    rig.start();
    rig.play(&[&a, &b], 100, &mut signal);
    a.unplug();
    let levels = rig.capture.levels();
    assert!(!levels[0].connected && levels[1].connected);
    assert!(rig.capture.warnings()[0].contains("disconnected"));
    rig.play(&[&b], 80, &mut signal);
    let opens = a.opens.load(Ordering::Relaxed);
    wait("more attempts", || {
        a.opens.load(Ordering::Relaxed) > opens + 2
    });
    a.plug_in();
    rig.play(&[&a, &b], 100, &mut signal);
    assert!(rig.capture.levels()[0].connected);
    assert!(rig.capture.warnings().is_empty());
    let report = rig.capture.stop().unwrap();
    assert!(rig.capture.fault().is_none());
    assert_eq!((report.gaps, report.duration_ms), (1, 14_000));

    let lost = &rig.tapes[0];
    lost.check_timeline();
    assert_eq!(
        lost.spans(),
        [(0, 5_000_000, false), (9_000_000, 14_000_000, true)]
    );
    assert_counts(&lost.samples()[80_000..], 180 * 800);
    rig.tapes[1].check_timeline();
    assert_counts(&rig.tapes[1].samples(), 0);
}

#[test]
fn losing_the_last_microphone_keeps_audio_and_keeps_trying() {
    let mic = FakeDevice::new(1);
    let rig = open(&[(&mic, false)], config());
    rig.start();
    rig.play(&[&mic], 30, &mut Signal::default());
    mic.unplug();
    assert!(rig.capture.warnings()[0].contains("No microphone is connected"));
    assert!(rig.capture.fault().is_none());
    wait("the partial block", || rig.capture.blocks_written() == 1);
    let started = Instant::now();
    rig.capture.stop().unwrap();
    assert!(started.elapsed() < Duration::from_secs(2));
    assert_counts(&rig.tapes[0].samples(), 0);
}

#[test]
fn a_write_error_stops_the_recording_and_keeps_what_was_saved() {
    let (a, b) = (FakeDevice::new(1), FakeDevice::new(1));
    let rig = open(&[(&a, false), (&b, false)], block_of(1_000));
    *lock(&rig.tapes[0].fail_after) = Some(2);
    rig.start();
    let mut signal = Signal::default();
    rig.play(&[&a, &b], 60, &mut signal);
    wait("the fault", || rig.capture.fault().is_some());
    assert_eq!(rig.capture.fault().unwrap().code, ErrorCode::DiskFull);
    let elapsed = rig.capture.elapsed_ms();
    for _ in 0..200 {
        rig.clock.advance(CHUNK_US);
        a.push(&signal.chunk());
        b.push(&signal.chunk());
    }
    rig.capture.resume();
    assert_eq!(rig.capture.elapsed_ms(), elapsed);
    rig.capture.stop().unwrap();
    assert_eq!(rig.tapes[0].samples().len(), 32_000);
    let other = rig.tapes[1].samples();
    assert!(other.len() >= 32_000 && other.len() <= 60 * 800);
    assert_counts(&other, 0);
}

#[test]
fn a_slow_writer_loses_a_counted_and_marked_stretch() {
    let mic = FakeDevice::new(1);
    let config = CaptureConfig {
        queue: Duration::from_secs(4),
        ..block_of(1_000)
    };
    let rig = open(&[(&mic, false)], config);
    rig.start();
    rig.tapes[0].hold.store(true, Ordering::Release);
    let mut signal = Signal::default();
    // 10 s arrive while nothing can be written. The writer must be stuck on its
    // first block of 1 s before the rest comes, or it could free buffers midway.
    let status = rig.capture.statuses().remove(0);
    for i in 0..200 {
        if i == 20 {
            wait("the writer to be stuck", || {
                status.queued.load(Ordering::Relaxed) == 1
            });
        }
        rig.clock.advance(CHUNK_US);
        mic.push(&signal.chunk());
    }
    assert!(status.queued.load(Ordering::Relaxed) <= 80);
    assert!(rig.capture.warnings()[0].contains("was lost"));
    rig.tapes[0].hold.store(false, Ordering::Release);
    wait("the backlog", || status.queued.load(Ordering::Relaxed) == 0);
    rig.play(&[&mic], 40, &mut signal);
    let report = rig.capture.stop().unwrap();
    let tape = &rig.tapes[0];
    tape.check_timeline();
    assert_eq!(report.gaps, 1);
    assert_eq!(
        tape.samples().len() as u64 + report.dropped_frames,
        240 * 800
    );
    assert!(report.dropped_frames > 4 * 16_000);
    // Time stays true on both sides of the loss.
    let gap = tape.spans().iter().position(|s| s.2).unwrap();
    assert_eq!(tape.spans()[gap].0, 10_000_000);
    assert_eq!(report.duration_ms, 12_000);
}

#[test]
fn a_stuck_writer_cannot_hold_stop_forever() {
    let mic = FakeDevice::new(1);
    let config = CaptureConfig {
        stop_timeout: Duration::from_millis(200),
        ..block_of(1_000)
    };
    let rig = open(&[(&mic, false)], config);
    rig.start();
    rig.tapes[0].hold.store(true, Ordering::Release);
    rig.play(&[&mic], 30, &mut Signal::default());
    let started = Instant::now();
    rig.capture.stop().unwrap();
    assert!(started.elapsed() < Duration::from_secs(2));
    assert_eq!(
        rig.capture.fault().unwrap().code,
        ErrorCode::StorageUnavailable
    );
    rig.tapes[0].hold.store(false, Ordering::Release);
}

#[test]
fn channels_are_kept_apart_or_averaged() {
    let mic = FakeDevice::new(2);
    let frames = 100 * 800;
    let interleaved: Vec<f32> = (0..frames)
        .flat_map(|i| [Signal::value(i), 1_000])
        .map(|v| f32::from(v) / 32_768.0)
        .collect();
    let record = |separate| {
        let rig = open(&[(&mic, separate)], config());
        rig.start();
        for chunk in interleaved.chunks(1_600) {
            rig.clock.advance(CHUNK_US);
            mic.push(chunk);
        }
        rig.capture.stop().unwrap();
        rig
    };

    let rig = record(true);
    let labels: Vec<String> = rig.capture.tracks().into_iter().map(|t| t.label).collect();
    assert_eq!(labels, ["Fake channel 1", "Fake channel 2"]);
    assert_eq!(rig.tapes[0].samples().len(), frames as usize);
    assert_counts(&rig.tapes[0].samples(), 0);
    assert!(rig.tapes[1].samples().iter().all(|&s| s == 1_000));

    let rig = record(false);
    assert_eq!(rig.capture.tracks()[0].label, "Fake");
    for (i, &s) in rig.tapes[0].samples().iter().enumerate() {
        let mean = (f32::from(Signal::value(i as i64)) + 1_000.0) / 2.0;
        assert!((f32::from(s) - mean).abs() <= 0.5);
    }
}

#[test]
fn a_device_that_returns_with_fewer_channels_reports_the_missing_one() {
    let mic = FakeDevice::new(2);
    let rig = open(&[(&mic, true)], config());
    rig.start();
    rig.clock.advance(CHUNK_US);
    mic.push(&[0.1; 1_600]);
    mic.unplug();
    mic.set_channels(1);
    mic.plug_in();
    rig.clock.advance(CHUNK_US);
    mic.push(&[0.1; 800]);
    let levels = rig.capture.levels();
    assert!(levels[0].connected && !levels[1].connected);
}

#[test]
fn one_clipped_channel_is_clipping_even_when_averaged() {
    let mic = FakeDevice::new(2);
    let rig = open(&[(&mic, false)], config());
    mic.push(&[1.0, 0.0].repeat(800));
    let level = &rig.capture.levels()[0];
    assert!(level.clipping);
    assert!((level.peak_db - -6.02).abs() < 0.01);
}

#[test]
fn a_dead_signal_is_reported_and_a_stalled_level_falls() {
    let mic = FakeDevice::new(1);
    let rig = open(&[(&mic, false)], config());
    for _ in 0..110 {
        rig.clock.advance(CHUNK_US);
        mic.push(&[0.0; 800]);
    }
    assert!(rig.capture.levels()[0].silent);
    assert!(rig.capture.warnings()[0].contains("no signal"));
    mic.push(&[0.5; 800]);
    assert!(rig.capture.levels()[0].peak_db > -7.0);
    rig.clock.advance(1_500_000);
    assert_eq!(rig.capture.levels()[0].peak_db, -90.0);
}

#[test]
fn a_silent_call_is_no_problem_but_a_dead_microphone_is() {
    let (mic, call) = (FakeDevice::new(1), FakeDevice::new(2));
    let mut rig = open(&[(&mic, false)], config());
    rig.plug(COMPUTER_SOUND, &call);
    rig.start();
    rig.switch(&[source("fake:0", false), TrackSource::computer()])
        .unwrap();
    for _ in 0..200 {
        rig.clock.advance(CHUNK_US);
        mic.push(&[0.1; CHUNK_FRAMES]);
        call.push(&[0.0; 2 * CHUNK_FRAMES]);
        rig.throttle();
    }
    assert_eq!(rig.capture.warnings(), Vec::<String>::new());
    assert!(rig.capture.levels()[1].silent);

    mic.unplug();
    let warnings = rig.capture.warnings();
    assert!(warnings[0].starts_with("No microphone"), "{warnings:?}");
}

#[test]
fn a_muted_microphone_records_silence_in_time_and_the_call_goes_on() {
    let (mic, call) = (FakeDevice::new(1), FakeDevice::new(1));
    let mut rig = open(&[(&mic, false)], config());
    rig.plug(COMPUTER_SOUND, &call);
    rig.start();
    rig.switch(&[source("fake:0", false), TrackSource::computer()])
        .unwrap();
    let mut signal = Signal::default();
    rig.play(&[&mic, &call], 20, &mut signal);
    assert!(!rig.capture.muted());

    rig.capture.set_muted(true);
    rig.play(&[&mic, &call], 20, &mut signal);
    let levels = rig.capture.levels();
    assert_eq!((levels[0].peak_db, levels[0].silent), (-90.0, true));
    assert!(levels[1].peak_db > -90.0, "the call is still heard");
    // A working microphone that is muted is not a broken one.
    assert_eq!(rig.capture.warnings(), Vec::<String>::new());

    rig.capture.set_muted(false);
    rig.play(&[&mic, &call], 20, &mut signal);
    let report = rig.capture.stop().unwrap();
    assert_eq!(
        (report.duration_ms, report.gaps, report.dropped_frames),
        (3_000, 0, 0)
    );

    // The switch gave the microphone a new track, before anything was heard.
    let [_, own, others] = &rig.tapes[..] else {
        panic!("three tracks")
    };
    let (own, others) = (own.samples(), others.samples());
    assert_eq!((own.len(), others.len()), (48_000, 48_000));
    // Every sample is where it would have been: silence took the place of
    // the voice and moved nothing.
    assert_counts(&own[..16_000], 0);
    assert!(own[16_000..32_000].iter().all(|&s| s == 0));
    assert_counts(&own[32_000..], 32_000);
    assert_counts(&others, 0);
    for tape in &rig.tapes[1..] {
        tape.check_timeline();
        assert_eq!(tape.spans().last().unwrap().1, 3_000_000);
    }
}

#[test]
fn bad_requests_are_refused() {
    let refuse = |sources: &[_]| match Capture::open(sources) {
        Ok(_) => panic!("opened"),
        Err(error) => {
            assert_eq!(error.code, ErrorCode::InvalidInput);
            error.message
        }
    };
    assert!(refuse(&[]).contains("at least one"));
    assert!(refuse(&[source("a", false), source("a", true)]).contains("more than once"));
    assert!(refuse(&[source("", false)]).contains("every track"));

    let mic = FakeDevice::new(1);
    let rig = open(&[(&mic, false)], config());
    assert!(rig.capture.start(vec![]).is_err());
    rig.start();
    let writer = Box::new(TapeWriter(Arc::default()));
    assert_eq!(
        rig.capture.start(vec![writer]).unwrap_err().code,
        ErrorCode::InvalidState
    );
}
