//! Listening to a meeting again, and erasing its audio on request. Nothing
//! here makes a sound: the output is a stand-in that is pulled by hand.

#[allow(dead_code)]
mod support;

use md_audio::{Player, Quiet, Start};
use md_engine::Engine;
use md_types::*;
use std::sync::Arc;
use std::time::{Duration, Instant};
use support::*;

fn talk() -> Vec<(u32, i16)> {
    (0..4).flat_map(|_| [(1000, 5000), (2500, 0)]).collect()
}

fn ready(b: &Bench, engine: &Engine) -> String {
    let m = engine
        .import(&b.wav("talk.wav", &talk()), None, false)
        .unwrap();
    wait_for(engine, &m.id, finished).id
}

fn player() -> (Player, Quiet) {
    let quiet = Quiet::default();
    let player = Player::with_output(Arc::new(quiet.clone()), Arc::new(|_| {}));
    (player, quiet)
}

fn whole(engine: &Engine, id: &str, from_ms: i64) -> Start {
    Start {
        meeting_id: id.into(),
        passage_id: None,
        sound: Box::new(engine.meeting_sound(id).unwrap()),
        from_ms,
        until_ms: None,
        speed: 1.0,
    }
}

/// Pulls until this many samples that are not silence were heard.
fn hear(quiet: &Quiet, count: usize) -> usize {
    let (mut heard, started) = (0, Instant::now());
    while heard < count && started.elapsed() < Duration::from_secs(5) {
        let Some(samples) = quiet.hear(160) else {
            break;
        };
        heard += samples.iter().filter(|s| **s != 0.0).count();
        std::thread::sleep(Duration::from_millis(1));
    }
    heard
}

fn until_unloaded(player: &Player) {
    let started = Instant::now();
    while player.state().is_some() {
        assert!(started.elapsed() < Duration::from_secs(5), "still loaded");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_meeting_and_one_passage_of_it_are_played_from_its_encrypted_audio() {
    let b = Bench::new();
    let engine = b.start(b.store());
    let id = ready(&b, &engine);
    let (player, quiet) = player();

    let playback = player.play(whole(&engine, &id, 0)).unwrap();
    assert!(playback.playing);
    assert!(
        (13_900..=14_100).contains(&playback.duration_ms),
        "{}",
        playback.duration_ms
    );
    assert!(hear(&quiet, 4_000) >= 4_000, "the first second is speech");
    player.pause();

    let segment = engine.store.transcript(&id).unwrap().segments.remove(0);
    let passage = engine.passage_sound(&segment.id).unwrap();
    assert_eq!(passage.meeting_id, id);
    assert!(passage.from_ms <= segment.start_ms && passage.until_ms > segment.end_ms);
    let playback = player
        .play(Start {
            meeting_id: passage.meeting_id,
            passage_id: Some(segment.id.clone()),
            sound: Box::new(passage.sound),
            from_ms: passage.from_ms,
            until_ms: Some(passage.until_ms),
            speed: 1.5,
        })
        .unwrap();
    assert_eq!(playback.passage_id, Some(segment.id));
    let started = Instant::now();
    while !player.state().is_some_and(|p| p.ended) {
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "the passage never ended"
        );
        quiet.hear(1_600);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(!quiet.is_open());
}

#[test]
fn deleting_the_audio_keeps_the_words_and_ends_what_plays() {
    let b = Bench::new();
    let engine = b.start(b.store());
    let id = ready(&b, &engine);
    let words = engine.store.transcript(&id).unwrap().segments.len();
    assert!(words > 0);
    let (player, quiet) = player();
    player.play(whole(&engine, &id, 0)).unwrap();
    hear(&quiet, 100);

    // As the retention does it, without telling the player first.
    engine.delete_audio(&id).unwrap();
    player.check();
    until_unloaded(&player);
    assert!(!quiet.is_open());

    let meeting = engine.store.meeting(&id).unwrap();
    assert_eq!(meeting.audio_state, AudioState::Disposed);
    assert_eq!(engine.store.transcript(&id).unwrap().segments.len(), words);
    // Nothing offers it any more.
    let gone = |e: AppError| e.code == ErrorCode::AudioDisposed;
    assert!(engine.meeting_sound(&id).err().is_some_and(gone));
    let segment = engine.store.transcript(&id).unwrap().segments.remove(0);
    assert!(engine.passage_sound(&segment.id).err().is_some_and(gone));
    assert!(engine.delete_audio(&id).err().is_some_and(gone));
}

#[test]
fn a_meeting_that_goes_to_the_trash_stops_playing() {
    let b = Bench::new();
    let engine = b.start(b.store());
    let id = ready(&b, &engine);
    let (player, quiet) = player();
    player.play(whole(&engine, &id, 1_000)).unwrap();
    hear(&quiet, 100);
    engine.trash_meeting(&id).unwrap();
    player.check();
    until_unloaded(&player);
    assert!(engine.meeting_sound(&id).is_err());
}
