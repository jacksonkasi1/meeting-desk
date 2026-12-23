//! Changing microphones while a recording runs.

use std::sync::atomic::Ordering;

use md_types::{ErrorCode, TrackSource, COMPUTER_SOUND};

use super::support::*;

#[test]
fn a_new_microphone_continues_the_same_recording_on_its_own_track() {
    let (a, b) = (FakeDevice::new(1), FakeDevice::new(1));
    let mut rig = open(&[(&a, false)], config());
    rig.plug("other", &b);
    let mut signal = Signal::default();
    rig.start();
    rig.play(&[&a], 250, &mut signal);
    rig.switch(&[source("other", false)]).unwrap();
    assert!(!a.push(&[0.0; 800]), "the old microphone is closed");
    let levels = rig.capture.levels();
    assert_eq!((levels.len(), levels[0].index), (1, 1));
    rig.play(&[&b], 100, &mut signal);
    assert_eq!(rig.capture.elapsed_ms(), 17_500);
    let report = rig.capture.stop().unwrap();
    assert!(rig.capture.fault().is_none());
    assert_eq!((report.duration_ms, report.dropped_frames), (17_500, 0));
    assert_eq!(report.drift_ppm.len(), 2);

    let (first, second) = (&rig.tapes[0], &rig.tapes[1]);
    first.check_timeline();
    second.check_timeline();
    assert_counts(&first.samples(), 0);
    assert_counts(&second.samples(), 250 * 800);
    assert_eq!(first.samples().len() + second.samples().len(), 350 * 800);
    assert_eq!(first.spans().last().unwrap().1, 12_500_000);
    assert_eq!(second.spans()[0], (12_500_000, 17_500_000, true));
    assert_eq!(rig.capture.blocks_written(), 3);
}

#[test]
fn the_other_people_on_a_call_stay_when_the_microphone_changes() {
    let (a, b, call) = (FakeDevice::new(1), FakeDevice::new(1), FakeDevice::new(1));
    let mut rig = open(&[(&a, false)], config());
    rig.plug("other", &b);
    rig.plug(COMPUTER_SOUND, &call);
    let mut signal = Signal::default();
    rig.start();
    rig.switch(&[source("fake:0", false), TrackSource::computer()])
        .unwrap();
    rig.play(&[&a, &call], 40, &mut signal);
    rig.switch(&[source("other", false), TrackSource::computer()])
        .unwrap();
    rig.play(&[&b, &call], 40, &mut signal);
    assert_eq!(call.opens.load(Ordering::Relaxed), 1);
    assert!(rig.capture.levels().iter().all(|l| l.connected));
    rig.capture.stop().unwrap();
}

#[test]
fn a_microphone_that_stays_loses_nothing_when_another_joins() {
    let (a, b) = (FakeDevice::new(1), FakeDevice::new(1));
    let mut rig = open(&[(&a, false)], config());
    rig.plug("other", &b);
    let mut signal = Signal::default();
    rig.start();
    rig.play(&[&a], 60, &mut signal);
    rig.switch(&[source("fake:0", false), source("other", false)])
        .unwrap();
    rig.play(&[&a, &b], 60, &mut signal);
    assert_eq!(a.opens.load(Ordering::Relaxed), 1, "it was never reopened");
    let indexes: Vec<u32> = rig.capture.levels().iter().map(|l| l.index).collect();
    assert_eq!(indexes, [1, 2]);
    rig.capture.stop().unwrap();
    let kept: Vec<i16> = [rig.tapes[0].samples(), rig.tapes[1].samples()].concat();
    assert_eq!(kept.len(), 120 * 800);
    assert_counts(&kept, 0);
    assert_counts(&rig.tapes[2].samples(), 60 * 800);
}

#[test]
fn a_microphone_that_cannot_open_leaves_the_recording_as_it_was() {
    let (a, b, c) = (FakeDevice::new(1), FakeDevice::new(1), FakeDevice::new(1));
    let mut rig = open(&[(&a, false)], config());
    rig.plug("works", &b);
    rig.plug("broken", &c);
    c.refuse_open.store(true, Ordering::Relaxed);
    let mut signal = Signal::default();
    rig.start();
    rig.play(&[&a], 60, &mut signal);
    let error = rig
        .switch(&[source("works", false), source("broken", false)])
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::DeviceUnavailable);
    assert!(!b.push(&[0.0; 800]), "the one that opened is closed again");
    assert!(rig.switch(&[]).is_err());
    // Storage that refuses the new tracks changes nothing either.
    let refused = rig.capture.switch(&[source("works", false)], |_| {
        Err(md_types::AppError::new(ErrorCode::DiskFull, "full"))
    });
    assert_eq!(refused.unwrap_err().code, ErrorCode::DiskFull);
    assert_eq!(rig.capture.tracks().len(), 1);
    rig.play(&[&a], 60, &mut signal);
    let report = rig.capture.stop().unwrap();
    assert_eq!((report.duration_ms, report.gaps), (6_000, 0));
    assert_eq!(rig.tapes[0].samples().len(), 120 * 800);
    assert_counts(&rig.tapes[0].samples(), 0);
}

#[test]
fn switching_while_paused_stays_paused() {
    let (a, b) = (FakeDevice::new(1), FakeDevice::new(1));
    let mut rig = open(&[(&a, false)], config());
    rig.plug("other", &b);
    let mut signal = Signal::default();
    rig.start();
    rig.play(&[&a], 60, &mut signal);
    rig.capture.pause();
    rig.switch(&[source("other", false)]).unwrap();
    rig.play(&[&b], 100, &mut signal);
    assert_eq!(rig.capture.elapsed_ms(), 3_000);
    assert!(rig.tapes[1].samples().is_empty());
    rig.capture.resume();
    rig.play(&[&b], 40, &mut signal);
    let report = rig.capture.stop().unwrap();
    assert_eq!(report.duration_ms, 5_000);
    assert_eq!(rig.tapes[0].spans(), [(0, 3_000_000, false)]);
    assert_eq!(rig.tapes[1].spans()[0].0, 3_000_000);
    assert_counts(&rig.tapes[1].samples(), 160 * 800);
}

#[test]
fn microphones_change_only_during_a_recording() {
    let a = FakeDevice::new(1);
    let mut rig = open(&[(&a, false)], config());
    let again = [source("fake:0", false)];
    assert_eq!(
        rig.switch(&again).unwrap_err().code,
        ErrorCode::InvalidState
    );
    rig.start();
    rig.capture.stop().unwrap();
    assert_eq!(
        rig.switch(&again).unwrap_err().code,
        ErrorCode::InvalidState
    );
}
