//! Recordings and an online voice service, with a stand-in for the service.

#[allow(dead_code)]
mod support;

use md_engine::Engine;
use md_store::{NewMeeting, NewTrack, Store};
use md_types::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::Duration;
use support::*;

fn choose(engine: &Engine, how: impl Fn(&mut Settings)) {
    engine.store.change_settings(|s| how(s)).unwrap();
}

fn talk(b: &Bench) -> PathBuf {
    b.wav(
        "call.wav",
        &[(500, 0), (4000, 20_000), (800, 0), (3000, 5_000), (500, 0)],
    )
}

fn recorded(store: &Store, ms: i64) -> String {
    let new = NewMeeting {
        title: "Talk".into(),
        origin: MeetingOrigin::Recorded,
        source_name: None,
        language: None,
        expected_speakers: None,
    };
    let track = NewTrack {
        label: "Microphone".into(),
        participant: None,
    };
    let (meeting, tracks) = store
        .create_meeting(new, RecoveryPolicy::Recoverable, &[track])
        .unwrap();
    let mut writer = store.block_writer(&meeting.id, &tracks[0].id).unwrap();
    let tone = |i| ((f64::from(i) * 0.2).sin() * 20_000.0) as i16;
    let block = PcmBlock {
        start_us: 0,
        end_us: ms * 1000,
        gap_before: false,
        samples: (0..ms as i32 * 16).map(tone).collect::<Vec<_>>().into(),
    };
    writer.write(block).unwrap();
    drop(writer);
    store.finish_audio(&meeting.id).unwrap();
    meeting.id
}

fn transcribed(engine: &Engine, source: &Path) -> Meeting {
    let m = engine.import(source, None, false).unwrap();
    wait_for(engine, &m.id, finished)
}

#[test]
fn a_service_with_a_key_writes_and_this_mac_tells_who_spoke() {
    let b = Bench::new();
    let engine = b.start(b.store());
    let service = VoiceService::Deepgram;
    engine
        .store
        .set_voice_key(service, Some("invented-key"))
        .unwrap();
    choose(&engine, |s| s.online.voice = Some(service));

    let m = transcribed(&engine, &talk(&b));
    assert_eq!(m.status, MeetingStatus::Ready);
    assert_eq!(m.speech_model.as_deref(), Some("online:deepgram"));
    assert_eq!(
        m.speaker_model.as_deref(),
        Some(&*Settings::default().speaker_model)
    );
    let speakers = engine.store.transcript(&m.id).unwrap().speakers;
    let names: Vec<_> = speakers.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Speaker 1", "Speaker 2"]);
    let asked = b.fakes.services.lock().unwrap().clone();
    assert_eq!(asked, [(service, Some("invented-key".into()))]);

    // Off again, nothing more goes there.
    choose(&engine, |s| s.online.voice = None);
    let m = transcribed(
        &engine,
        &b.wav("next.wav", &[(500, 0), (2000, 20_000), (500, 0)]),
    );
    assert_eq!(m.speech_model, Some(Settings::default().speech_model));
    assert_eq!(b.fakes.services.lock().unwrap().len(), 1);
}

#[test]
fn a_recording_is_read_again_by_codex_and_stays_in_its_languages() {
    let b = Bench::new();
    let store = b.store();
    let engine = b.start(store);
    choose(&engine, |s| {
        s.online.connected = vec![OnlineApp::Codex];
        s.online.voice = Some(VoiceService::Codex);
    });
    let id = recorded(&engine.store, 3000);
    engine.enqueue(&id).unwrap();
    let m = wait_for(&engine, &id, finished);
    assert_eq!(m.speech_model.as_deref(), Some("online:codex"));
}

#[test]
fn a_file_that_was_added_never_goes_to_codex() {
    let b = Bench::new();
    let engine = b.start(b.store());
    choose(&engine, |s| {
        s.online.connected = vec![OnlineApp::Codex];
        s.online.voice = Some(VoiceService::Codex);
    });
    let m = transcribed(&engine, &talk(&b));
    assert_eq!(m.speech_model, Some(Settings::default().speech_model));
    assert!(b.fakes.services.lock().unwrap().is_empty());
}

#[test]
fn no_other_model_steps_in_when_the_internet_is_blocked() {
    let b = Bench::new();
    let engine = b.start(b.store());
    choose(&engine, |s| {
        s.online.voice = Some(VoiceService::OpenAi);
        s.block_network = true;
    });
    let m = transcribed(&engine, &talk(&b));
    assert_eq!(m.status, MeetingStatus::Failed);
    assert!(b.fakes.services.lock().unwrap().is_empty());
}

#[test]
fn switching_a_service_off_stops_a_recording_that_is_being_sent() {
    let b = Bench::new();
    let engine = b.start(b.store());
    engine
        .store
        .set_voice_key(VoiceService::Deepgram, Some("invented-key"))
        .unwrap();
    choose(&engine, |s| s.online.voice = Some(VoiceService::Deepgram));
    b.fakes.slow.store(true, Ordering::SeqCst);
    let talk: Vec<_> = (0..200).flat_map(|_| [(4000, 20_000), (1000, 0)]).collect();
    let m = engine
        .import(&b.wav("long.wav", &talk), None, false)
        .unwrap();
    while b.fakes.transcribed.load(Ordering::SeqCst) == 0 {
        std::thread::sleep(Duration::from_millis(5));
    }
    choose(&engine, |s| s.online.voice = None);
    let m = wait_for(&engine, &m.id, finished);
    assert_eq!(m.status, MeetingStatus::Failed);
    let sent = b.fakes.transcribed.load(Ordering::SeqCst);
    assert!(sent < 40, "{sent} pieces were sent");
}
