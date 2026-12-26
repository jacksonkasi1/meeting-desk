//! Changing a recording while it runs.

#[allow(dead_code)]
mod support;

use md_types::*;
use std::time::Duration;
use support::Bench;

fn source(device: &InputDevice, separate_channels: bool) -> TrackSource {
    TrackSource {
        device_id: device.id.clone(),
        separate_channels,
        participant: None,
    }
}

#[test]
fn changes_need_a_recording() {
    let b = Bench::new();
    let engine = b.start(b.store());
    let language = engine.set_recording_language(Some("ta".into()));
    let sources = engine.set_recording_sources(&[]);
    let muted = engine.mute_recording(true);
    for result in [language, sources, muted] {
        assert_eq!(result.unwrap_err().code, ErrorCode::InvalidState);
    }
    engine.shutdown();
}

/// Records about three seconds and keeps nothing.
#[test]
#[ignore = "needs a microphone and may show the macOS permission prompt"]
fn language_and_microphones_change_while_recording() {
    let b = Bench::new();
    let engine = b.start(b.store());
    let device = md_audio::input_devices()
        .unwrap()
        .into_iter()
        .find(|d| d.is_default)
        .expect("a default microphone");
    let before = [source(&device, false)];
    let status = engine.start_recording("Changes", &before, None).unwrap();
    assert_eq!((status.language, &status.sources[..]), (None, &before[..]));
    std::thread::sleep(Duration::from_secs(1));

    let status = engine.set_recording_language(Some("ta".into())).unwrap();
    assert_eq!(status.language.as_deref(), Some("ta"));
    let id = status.meeting_id;
    let meeting = engine.store.meeting(&id).unwrap();
    assert_eq!(meeting.language.as_deref(), Some("ta"));

    engine.set_recording_sources(&before).unwrap();
    assert_eq!(engine.store.tracks(&id).unwrap().len(), 1, "no change");
    let missing = TrackSource {
        device_id: "missing".into(),
        ..before[0].clone()
    };
    engine.set_recording_sources(&[missing]).unwrap_err();
    let status = engine.recording_status().unwrap();
    assert_eq!(status.sources, before);
    assert!(status.levels[0].connected);
    assert_eq!(engine.store.tracks(&id).unwrap().len(), 1);

    // Muted through a pause and a change of microphones, until it is taken back.
    assert!(engine.mute_recording(true).unwrap().muted);
    engine.pause_recording().unwrap();
    let after = [source(&device, true)];
    let status = engine.set_recording_sources(&after).unwrap();
    assert_eq!(status.phase, RecordingPhase::Paused);
    assert_eq!(status.sources, after);
    assert!(engine.resume_recording().unwrap().muted);
    assert!(!engine.mute_recording(false).unwrap().muted);
    std::thread::sleep(Duration::from_secs(1));
    engine.stop_recording().unwrap();
    for track in engine.store.tracks(&id).unwrap() {
        let blocks = engine.store.blocks(&id, track.index).unwrap();
        assert!(!blocks.is_empty(), "track {} is empty", track.index);
        for block in blocks {
            engine
                .store
                .read_block(&id, track.index, block.seq)
                .unwrap();
        }
    }
    engine.shutdown();
}
