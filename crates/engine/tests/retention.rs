//! When audio and unfinished work are removed, and when they must not be.

#[allow(dead_code)]
mod support;

use md_engine::Engine;
use md_store::*;
use md_types::*;
use std::sync::atomic::Ordering;
use std::time::Duration;
use support::*;

const DAY_MS: i64 = 86_400_000;

fn talk() -> Vec<(u32, i16)> {
    (0..30).flat_map(|_| [(1000, 5000), (2500, 0)]).collect()
}

fn store_with(b: &Bench, change: impl FnOnce(&mut Settings)) -> Store {
    let store = b.store();
    let mut settings = store.settings().unwrap();
    change(&mut settings);
    store.save_settings(&settings).unwrap();
    store
}

/// A recording that was cut off after three seconds.
fn interrupted_recording(store: &Store, recovery: RecoveryPolicy) -> String {
    let new = NewMeeting {
        title: "Board".into(),
        origin: MeetingOrigin::Recorded,
        source_name: None,
        language: None,
        expected_speakers: None,
    };
    let track = NewTrack {
        label: "Mic".into(),
        participant: None,
    };
    let (m, tracks) = store.create_meeting(new, recovery, &[track]).unwrap();
    let mut writer = store.block_writer(&m.id, &tracks[0].id).unwrap();
    for i in 0..3 {
        writer
            .write(PcmBlock {
                start_us: i * 1_000_000,
                end_us: (i + 1) * 1_000_000,
                gap_before: false,
                samples: zeroize::Zeroizing::new(vec![5000; 16_000]),
            })
            .unwrap();
    }
    m.id
}

fn restart(b: &Bench, engine: Engine) -> Engine {
    engine.shutdown();
    drop(engine);
    b.start(b.store())
}

#[test]
fn removing_audio_also_removes_unfinished_work() {
    let b = Bench::new();
    let engine = b.start(b.store());
    let source = b.wav("a.wav", &talk());
    let m = engine.import(&source, None, false).unwrap();
    wait_for(&engine, &m.id, finished);

    b.fakes.slow.store(true, Ordering::SeqCst);
    let before = b.fakes.transcribed.load(Ordering::SeqCst);
    let job = engine.enqueue(&m.id).unwrap();
    while b.fakes.transcribed.load(Ordering::SeqCst) < before + 5 {
        std::thread::sleep(Duration::from_millis(5));
    }
    engine.cancel(&job.id).unwrap();
    wait_for(&engine, &m.id, finished);
    assert!(engine.store.checkpoint_count(&m.id).unwrap() > 0);

    let m = engine.finish_review(&m.id).unwrap();
    assert_eq!(m.audio_state, AudioState::Disposed);
    assert_eq!(engine.store.checkpoint_count(&m.id).unwrap(), 0);
}

#[test]
fn an_empty_transcript_does_not_cost_the_audio() {
    let b = Bench::new();
    let store = store_with(&b, |s| s.retention = RetentionPolicy::AfterTranscription);
    let engine = b.start(store);
    let source = b.wav("quiet.wav", &[(5000, 300)]);
    let m = engine.import(&source, None, false).unwrap();
    let m = wait_for(&engine, &m.id, finished);
    assert_eq!(m.status, MeetingStatus::NeedsReview);
    engine.sweep(m.created_at_ms + DAY_MS).unwrap();
    assert!(engine.store.audio_available(&m.id).unwrap());
    // The user decides.
    engine.finish_review(&m.id).unwrap();
    assert!(!engine.store.audio_available(&m.id).unwrap());
}

#[test]
fn a_failed_meeting_is_deleted_at_the_age_limit() {
    let b = Bench::new();
    let store = store_with(&b, |s| s.transcript_retention_days = Some(30));
    *b.fakes.crash_after.lock().unwrap() = Some(0);
    let engine = b.start(store);
    let source = b.wav("a.wav", &talk());
    let m = engine.import(&source, None, false).unwrap();
    let m = wait_for(&engine, &m.id, |m| m.status == MeetingStatus::Failed);
    engine.sweep(m.created_at_ms + 29 * DAY_MS).unwrap();
    assert!(engine.store.meeting(&m.id).is_ok());
    engine.sweep(m.created_at_ms + 30 * DAY_MS).unwrap();
    assert!(engine.store.meeting(&m.id).is_err());
}

#[test]
fn notes_outlive_the_audio_and_go_only_with_the_whole_meeting() {
    let b = Bench::new();
    let store = store_with(&b, |s| {
        s.retention = RetentionPolicy::AfterSevenDays;
        s.transcript_retention_days = Some(30);
    });
    let engine = b.start(store);
    let source = b.wav("a.wav", &talk());
    let m = engine.import(&source, None, false).unwrap();
    let text = serde_json::json!([{ "type": "text", "text": "Call Ravi" }]);
    let notes = serde_json::json!({ "type": "doc", "content": [
        { "type": "paragraph", "content": text },
    ]});
    // At once, while it is being transcribed.
    engine.store.save_notes_document(&m.id, &notes).unwrap();
    wait_for(&engine, &m.id, finished);
    engine.enqueue(&m.id).unwrap();
    let m = wait_for(&engine, &m.id, finished);
    engine.finish_review(&m.id).unwrap();
    assert_eq!(
        engine.store.notes_document(&m.id).unwrap().doc,
        Some(notes.clone())
    );

    engine.sweep(m.created_at_ms + 29 * DAY_MS).unwrap();
    assert!(!engine.store.audio_available(&m.id).unwrap());
    assert_eq!(
        engine.store.notes_document(&m.id).unwrap().doc,
        Some(notes.clone())
    );
    engine.sweep(m.created_at_ms + 30 * DAY_MS).unwrap();
    assert!(engine.store.meeting(&m.id).is_err());
    assert!(engine.store.notes_document(&m.id).is_err());
}

#[test]
fn a_recording_on_an_unplugged_drive_is_recovered_once_it_is_back() {
    let b = Bench::new();
    let drive = b.dir.path().join("drive");
    let away = b.dir.path().join("away");
    std::fs::create_dir(&drive).unwrap();
    let store = b.store();
    store.set_audio_dir(Some(&drive)).unwrap();
    let id = interrupted_recording(&store, RecoveryPolicy::Recoverable);
    drop(store);

    std::fs::rename(&drive, &away).unwrap();
    let engine = b.start(b.store());
    assert!(b.notices.lock().unwrap()[0].contains("not connected"));

    std::fs::rename(&away, &drive).unwrap();
    let engine = restart(&b, engine);
    let m = wait_for(&engine, &id, finished);
    assert_eq!(m.duration_ms, 3000, "{m:?} {:?}", b.notices.lock().unwrap());
}

#[test]
fn quitting_warns_only_when_a_recording_would_be_lost() {
    let b = Bench::new();
    let store = b.store();
    interrupted_recording(&store, RecoveryPolicy::Recoverable);
    assert_eq!(store.lost_on_exit().unwrap(), 0);
    let id = interrupted_recording(&store, RecoveryPolicy::MemoryOnly);
    assert_eq!(store.lost_on_exit().unwrap(), 1);
    drop(store);

    // The warning is true: after a restart nothing can be read.
    let engine = b.start(b.store());
    assert!(!engine.store.audio_available(&id).unwrap());
    assert!(engine.enqueue(&id).is_err());
}
