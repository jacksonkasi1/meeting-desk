//! Timestamps under drift, dropouts and long recordings.

use std::sync::{atomic::Ordering, Arc};

use super::support::*;
use crate::capture::shared::lock;

/// Host time at which a device running `ppm` fast has produced `chunks`.
fn arrival(chunks: i64, ppm: f64) -> i64 {
    (chunks as f64 * CHUNK_US as f64 / (1.0 + ppm * 1e-6)).round() as i64
}

#[test]
fn a_dropout_inside_a_block_splits_it_at_the_right_place() {
    let mic = FakeDevice::new(1);
    let rig = open(&[(&mic, false)], config());
    let mut signal = Signal::default();
    rig.start();
    rig.play(&[&mic], 60, &mut signal);
    // 800 ms never reach us, with no error from the device.
    rig.clock.advance(800_000);
    rig.play(&[&mic], 100, &mut signal);
    let report = rig.capture.stop().unwrap();
    let tape = &rig.tapes[0];
    tape.check_timeline();
    assert_eq!(
        tape.spans(),
        [(0, 3_000_000, false), (3_800_000, 8_800_000, true)]
    );
    assert_counts(&tape.samples(), 0);
    assert_eq!((report.gaps, report.duration_ms), (1, 8_800));
}

#[test]
fn a_dropout_at_a_block_edge_is_still_marked() {
    let mic = FakeDevice::new(1);
    let rig = open(&[(&mic, false)], config());
    let mut signal = Signal::default();
    rig.start();
    // The block is one chunk short of full when the late audio begins.
    rig.play(&[&mic], 199, &mut signal);
    rig.clock.advance(500_000);
    rig.play(&[&mic], 60, &mut signal);
    rig.capture.stop().unwrap();
    let spans = rig.tapes[0].spans();
    rig.tapes[0].check_timeline();
    assert_eq!(
        spans,
        [(0, 9_950_000, false), (10_450_000, 13_450_000, true)]
    );
}

#[test]
fn late_delivery_that_catches_up_leaves_no_mark() {
    let mic = FakeDevice::new(1);
    let rig = open(&[(&mic, false)], config());
    let mut signal = Signal::default();
    rig.start();
    rig.play(&[&mic], 190, &mut signal);
    rig.clock.advance(CHUNK_US * 15);
    for _ in 0..15 {
        mic.push(&signal.chunk());
    }
    rig.play(&[&mic], 100, &mut signal);
    let report = rig.capture.stop().unwrap();
    assert_eq!(report.gaps, 0);
    rig.tapes[0].check_timeline();
    assert_counts(&rig.tapes[0].samples(), 0);
    assert_eq!(rig.tapes[0].spans().last().unwrap().1, 15_250_000);
}

#[test]
fn two_drifting_devices_share_one_timeline() {
    let (a, b) = (FakeDevice::new(1), FakeDevice::new(1));
    let rig = open(&[(&a, false), (&b, false)], config());
    let start = 1_000_000_000;
    rig.start();
    let (ppm_a, ppm_b) = (120.0, -80.0);
    let host_seconds = 30 * 60;
    let samples = vec![0.1f32; 800];
    let (mut sent_a, mut sent_b) = (0, 0);
    let end = host_seconds * 1_000_000;
    // Deliver each device's chunks in the order they would really arrive.
    loop {
        let (next_a, next_b) = (arrival(sent_a + 1, ppm_a), arrival(sent_b + 1, ppm_b));
        let next = next_a.min(next_b);
        if next > end {
            break;
        }
        rig.clock.set(start + next);
        if next_a <= next_b {
            a.push(&samples);
            sent_a += 1;
        } else {
            b.push(&samples);
            sent_b += 1;
        }
        if (sent_a + sent_b) % 100 == 0 {
            rig.throttle();
        }
    }
    rig.clock.set(start + end);
    let report = rig.capture.stop().unwrap();
    assert!(
        (report.drift_ppm[0] - 120.0).abs() < 2.0,
        "{:?}",
        report.drift_ppm
    );
    assert!(
        (report.drift_ppm[1] - -80.0).abs() < 2.0,
        "{:?}",
        report.drift_ppm
    );
    assert_eq!((report.gaps, report.dropped_frames), (0, 0));

    // Without correction the devices would be 360 ms apart by now.
    for (tape, sent) in rig.tapes.iter().zip([sent_a, sent_b]) {
        tape.check_timeline();
        assert_eq!(tape.samples().len() as i64, sent * 800);
        let last = tape.spans().last().unwrap().1;
        assert!((last - end).abs() < 55_000, "ends {} us off", last - end);
    }
}

#[test]
fn eight_hours_stay_bounded_and_on_time() {
    const HOURS: i64 = 8;
    let mic = FakeDevice::new(1);
    let rig = open(&[(&mic, false)], config());
    let tape = Arc::clone(&rig.tapes[0]);
    rig.start();
    let ppm = 60.0;
    let samples: Vec<f32> = (0..800)
        .map(|i| ((i % 100) as f32 - 50.0) / 200.0)
        .collect();
    let chunks = HOURS * 3_600 * 20;
    let status = rig.capture.statuses().remove(0);
    let (mut most_queued, mut stored, mut count, mut end) = (0, 0u64, 0, 0i64);
    let mut drain = || {
        for block in lock(&tape.blocks).drain(..) {
            assert!(!block.gap);
            assert_eq!(block.start_us, end, "time jumped");
            assert!(block.samples.len() <= 160_000);
            // Device time corrected to host time, within 10 ms throughout.
            stored += block.samples.len() as u64;
            count += 1;
            end = block.end_us;
            let truth = (stored as f64 * 62.5 / (1.0 + ppm * 1e-6)) as i64;
            assert!(
                (end - truth).abs() < 10_000,
                "{} us off after {truth}",
                end - truth
            );
        }
    };
    for i in 1..=chunks {
        rig.clock.set(1_000_000_000 + arrival(i, ppm));
        mic.push(&samples);
        if i % 50 == 0 {
            most_queued = most_queued.max(status.queued.load(Ordering::Relaxed));
            rig.throttle();
            drain();
        }
    }
    let report = rig.capture.stop().unwrap();
    drain();
    assert_eq!(stored, chunks as u64 * 800);
    assert_eq!(count, HOURS * 360);
    assert!(most_queued <= 600);
    assert_eq!((report.gaps, report.dropped_frames), (0, 0));
    assert!((report.drift_ppm[0] - 60.0).abs() < 1.0);
    assert!((report.duration_ms - HOURS * 3_600_000).abs() < 2_000);
}
