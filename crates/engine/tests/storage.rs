//! What can be cleaned at once, and what has to stay.

#[allow(dead_code)]
mod support;

use md_engine::Engine;
use md_store::{NewMeeting, NewTrack};
use md_types::*;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::atomic::Ordering;
use support::*;

fn talk() -> Vec<(u32, i16)> {
    (0..30).flat_map(|_| [(1000, 5000), (2500, 0)]).collect()
}

fn add(b: &Bench, engine: &Engine, name: &str, sound: &[(u32, i16)]) -> String {
    let m = engine.import(&b.wav(name, sound), None, false).unwrap();
    wait_for(engine, &m.id, finished).id
}

fn ready(b: &Bench, engine: &Engine, name: &str) -> String {
    add(b, engine, name, &talk())
}

/// As while its recording runs.
fn being_recorded(engine: &Engine) -> String {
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
    let (m, tracks) = engine
        .store
        .create_meeting(new, RecoveryPolicy::Recoverable, &[track])
        .unwrap();
    let mut writer = engine.store.block_writer(&m.id, &tracks[0].id).unwrap();
    writer
        .write(PcmBlock {
            start_us: 0,
            end_us: 1_000_000,
            gap_before: false,
            samples: zeroize::Zeroizing::new(vec![5000; 16_000]),
        })
        .unwrap();
    assert_eq!(m.status, MeetingStatus::Recording);
    m.id
}

fn report(engine: &Engine) -> StorageReport {
    engine.storage_report(vec![]).unwrap()
}

fn cleaned(done: u32, left: u32) -> Cleaned {
    Cleaned { done, left }
}

fn has_audio(engine: &Engine, id: &str) -> bool {
    engine.store.audio_available(id).unwrap()
}

/// Files in a folder that is locked cannot be removed.
fn lock(folder: &Path, locked: bool) {
    let mode = if locked { 0o500 } else { 0o700 };
    std::fs::set_permissions(folder, std::fs::Permissions::from_mode(mode)).unwrap();
}

#[test]
fn recordings_go_and_transcripts_stay() {
    let b = Bench::new();
    let engine = b.start(b.store());
    let (first, second) = (ready(&b, &engine, "a.wav"), ready(&b, &engine, "b.wav"));
    let silent = add(&b, &engine, "quiet.wav", &[(5000, 300)]);
    let recorded = being_recorded(&engine);
    let trashed = ready(&b, &engine, "c.wav");
    engine.trash_meeting(&trashed).unwrap();

    let before = report(&engine);
    assert_eq!((before.audio.meetings, before.audio.kept), (2, 2));
    assert!(before.audio.bytes > 0 && before.trash.bytes > 0);

    // Those without a transcript were never to go, so they are not counted.
    assert_eq!(engine.clean(StorageKind::Audio).unwrap(), cleaned(2, 0));
    for id in [&first, &second] {
        assert!(!has_audio(&engine, id));
        assert!(engine.store.passage_count(id).unwrap() > 0);
    }
    for id in [&silent, &recorded] {
        assert!(has_audio(&engine, id));
    }
    let after = report(&engine);
    assert_eq!((after.audio.meetings, after.audio.kept), (0, 2));
    assert!(after.audio.bytes < before.audio.bytes);
    assert_eq!(after.trash, before.trash);
    assert_eq!(after.text.meetings, before.text.meetings);
    assert_eq!(engine.clean(StorageKind::Audio).unwrap(), cleaned(0, 0));
}

#[test]
fn a_recording_being_transcribed_again_is_left_alone() {
    let b = Bench::new();
    let engine = b.start(b.store());
    let (idle, busy) = (ready(&b, &engine, "a.wav"), ready(&b, &engine, "b.wav"));
    b.fakes.slow.store(true, Ordering::SeqCst);
    engine.enqueue(&busy).unwrap();

    let audio = report(&engine).audio;
    assert_eq!((audio.meetings, audio.kept), (1, 1));
    assert_eq!(engine.clean(StorageKind::Audio).unwrap(), cleaned(1, 1));
    assert!(!has_audio(&engine, &idle));
    assert!(has_audio(&engine, &busy));
    // Its work was not disturbed either.
    b.fakes.slow.store(false, Ordering::SeqCst);
    let m = wait_for(&engine, &busy, finished);
    assert_eq!(m.status, MeetingStatus::Ready);
}

#[test]
fn one_recording_that_cannot_go_does_not_keep_the_others() {
    let b = Bench::new();
    let engine = b.start(b.store());
    let all = ["a.wav", "b.wav", "c.wav"].map(|name| ready(&b, &engine, name));
    let stuck = engine.store.audio_folder(&all[1]).unwrap();
    lock(&stuck, true);
    assert_eq!(engine.clean(StorageKind::Audio).unwrap(), cleaned(2, 1));
    assert!(stuck.is_dir());

    // With nothing else to do, the reason says more than a count.
    assert!(engine.clean(StorageKind::Audio).is_err());
    lock(&stuck, false);
    assert_eq!(engine.clean(StorageKind::Audio).unwrap(), cleaned(1, 0));
    assert!(!stuck.exists());
    assert_eq!(report(&engine).audio, StoredAudio::default());
}

#[test]
fn meetings_go_to_the_trash_and_can_come_back() {
    let b = Bench::new();
    let engine = b.start(b.store());
    let all = ["a.wav", "b.wav"].map(|name| ready(&b, &engine, name));
    let recorded = being_recorded(&engine);
    engine.store.new_quick_note().unwrap();
    let before = report(&engine).text;
    assert_eq!((before.meetings, before.quick_notes), (2, 1));

    assert_eq!(engine.clean(StorageKind::Meetings).unwrap(), cleaned(2, 1));
    let after = report(&engine);
    assert_eq!((after.text.meetings, after.text.quick_notes), (0, 1));
    assert_eq!(after.trash.meetings, 2);
    assert!(engine.store.meeting(&recorded).is_ok());

    engine.restore_meeting(&all[0]).unwrap();
    assert!(has_audio(&engine, &all[0]));
    assert!(engine.store.passage_count(&all[0]).unwrap() > 0);
}

#[test]
fn emptying_the_trash_is_final_and_touches_nothing_else() {
    let b = Bench::new();
    let engine = b.start(b.store());
    let (gone, kept) = (ready(&b, &engine, "a.wav"), ready(&b, &engine, "b.wav"));
    let folder = engine.store.audio_folder(&gone).unwrap();
    engine.trash_meeting(&gone).unwrap();

    assert_eq!(engine.clean(StorageKind::Trash).unwrap(), cleaned(1, 0));
    assert!(!folder.exists());
    assert!(engine.restore_meeting(&gone).is_err());
    assert!(has_audio(&engine, &kept));
    assert_eq!(report(&engine).trash, StoredTrash::default());
    assert_eq!(engine.clean(StorageKind::Trash).unwrap(), cleaned(0, 0));
}

#[test]
fn deleting_the_index_turns_searching_by_meaning_off() {
    let b = Bench::new();
    let engine = b.start(b.store());
    ready(&b, &engine, "a.wav");
    assert!(engine.store.settings().unwrap().search_by_meaning);
    engine.clean(StorageKind::Index).unwrap();
    assert!(!engine.store.settings().unwrap().search_by_meaning);
    let index = report(&engine).index;
    assert_eq!((index.state, index.indexed), (SearchIndexState::Off, 0));
    assert_eq!(report(&engine).text.meetings, 1);
}

#[test]
fn the_largest_model_comes_first_and_the_disk_has_figures() {
    let b = Bench::new();
    let engine = b.start(b.store());
    let model = |id: &str, bytes| StoredModel {
        id: id.into(),
        name: id.into(),
        purpose: ModelPurpose::Summary,
        bytes,
        active: false,
    };
    let models = vec![model("small", 1), model("large", 9), model("middle", 5)];
    let report = engine.storage_report(models).unwrap();
    let ids: Vec<_> = report.models.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids, ["large", "middle", "small"]);
    assert!(report.free_bytes > 0 && report.disk_bytes > report.free_bytes);
    assert!(report.text.bytes > 0);
}
