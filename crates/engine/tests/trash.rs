//! Deleting to the Trash, and what empties it.

#[allow(dead_code)]
mod support;

use md_engine::Engine;
use md_store::Moment;
use md_types::*;
use std::sync::atomic::Ordering;
use support::*;

const DAY_MS: i64 = 86_400_000;

fn talk() -> Vec<(u32, i16)> {
    (0..30).flat_map(|_| [(1000, 5000), (2500, 0)]).collect()
}

fn ready(b: &Bench, engine: &Engine, name: &str) -> Meeting {
    let m = engine.import(&b.wav(name, &talk()), None, false).unwrap();
    wait_for(engine, &m.id, finished)
}

fn later(days: i64) -> Moment {
    let now = Moment::now();
    Moment {
        up_ms: now.up_ms + days * DAY_MS,
        wall_ms: now.wall_ms + days * DAY_MS,
        ..now
    }
}

#[test]
fn the_trash_is_emptied_after_thirty_days_and_not_before() {
    let b = Bench::new();
    let engine = b.start(b.store());
    let (old, kept) = (ready(&b, &engine, "a.wav"), ready(&b, &engine, "b.wav"));
    let audio = engine.store.audio_folder(&old.id).unwrap();
    engine.trash_meeting(&old.id).unwrap();
    assert!(engine.store.meeting(&old.id).is_err());
    assert!(audio.is_dir());

    assert!(!engine.sweep_trash(&later(29)).unwrap());
    let wrong_year = Moment {
        wall_ms: Moment::now().wall_ms + 4000 * DAY_MS,
        ..later(29)
    };
    assert!(!engine.sweep_trash(&wrong_year).unwrap());
    assert_eq!(engine.store.trash().unwrap().len(), 1);

    assert!(engine.sweep_trash(&later(30)).unwrap());
    assert!(engine.store.trash().unwrap().is_empty());
    assert!(!audio.exists());
    assert!(engine.restore_meeting(&old.id).is_err());
    assert!(engine.store.meeting(&kept.id).is_ok());
    assert!(!engine.sweep_trash(&later(60)).unwrap());
}

#[test]
fn only_what_is_in_the_trash_is_deleted_from_it() {
    let b = Bench::new();
    let engine = b.start(b.store());
    let all: Vec<_> = ["a.wav", "b.wav", "c.wav"]
        .map(|name| ready(&b, &engine, name).id)
        .into();
    engine.trash_meeting(&all[0]).unwrap();
    engine.trash_meeting(&all[1]).unwrap();
    engine.restore_meeting(&all[1]).unwrap();
    // One was restored in the meantime, one never deleted.
    engine.delete_trashed(&all).unwrap();
    assert!(engine.store.trash().unwrap().is_empty());
    assert!(engine.store.meeting(&all[0]).is_err());
    assert!(engine.store.audio_available(&all[1]).unwrap());
    assert!(engine.store.audio_available(&all[2]).unwrap());
}

#[test]
fn a_meeting_being_transcribed_is_stopped_and_can_be_tried_again() {
    let b = Bench::new();
    b.fakes.slow.store(true, Ordering::SeqCst);
    let engine = b.start(b.store());
    let m = engine
        .import(&b.wav("a.wav", &talk()), None, false)
        .unwrap();
    wait_for(&engine, &m.id, |m| m.status == MeetingStatus::Processing);
    engine.trash_meeting(&m.id).unwrap();
    assert!(engine.store.jobs().unwrap().is_empty());
    assert!(!engine.is_busy());

    let back = engine.restore_meeting(&m.id).unwrap();
    assert_eq!(back.status, MeetingStatus::Cancelled);
    b.fakes.slow.store(false, Ordering::SeqCst);
    let job = engine.store.jobs().unwrap().remove(0);
    engine.retry(&job.id).unwrap();
    let m = wait_for(&engine, &m.id, finished);
    assert_eq!(engine.store.job(&job.id).unwrap().error, None);
    assert_eq!((m.status, m.speaker_count), (MeetingStatus::Ready, 1));
    assert!(b.notices.lock().unwrap().is_empty());
}

#[test]
fn audio_and_age_limits_go_on_in_the_trash() {
    let b = Bench::new();
    let store = b.store();
    let settings = Settings {
        retention: RetentionPolicy::AfterSevenDays,
        transcript_retention_days: Some(20),
        ..store.settings().unwrap()
    };
    store.save_settings(&settings).unwrap();
    let engine = b.start(store);
    let m = ready(&b, &engine, "a.wav");
    let folder = engine.store.audio_folder(&m.id).unwrap();
    engine.trash_meeting(&m.id).unwrap();

    engine.sweep(m.created_at_ms + 6 * DAY_MS).unwrap();
    assert!(engine.store.audio_available(&m.id).unwrap());
    engine.sweep(m.created_at_ms + 7 * DAY_MS).unwrap();
    assert!(!engine.store.audio_available(&m.id).unwrap());
    assert!(!folder.exists());
    // Its words are still there to be restored.
    engine.restore_meeting(&m.id).unwrap();
    let words = engine.store.transcript(&m.id).unwrap();
    assert!(!words.segments.is_empty());

    engine.trash_meeting(&m.id).unwrap();
    engine.sweep(m.created_at_ms + 20 * DAY_MS).unwrap();
    assert!(engine.store.trash().unwrap().is_empty());
}

#[test]
fn only_a_file_that_waits_is_taken_back() {
    let b = Bench::new();
    b.fakes.slow.store(true, Ordering::SeqCst);
    let engine = b.start(b.store());
    let import = |name| engine.import(&b.wav(name, &talk()), None, false).unwrap();
    let running = import("a.wav");
    wait_for(&engine, &running.id, |m| {
        m.status == MeetingStatus::Processing
    });
    let waiting = import("b.wav");
    assert!(engine.take_back_import(&waiting.id).unwrap());
    assert!(engine.store.meeting(&waiting.id).is_err());
    assert!(engine.store.trash().unwrap().is_empty(), "not a deletion");
    assert!(!engine.take_back_import(&running.id).unwrap());
    assert!(engine.store.meeting(&running.id).is_ok());
}
