//! A finished meeting that is recorded further, with fake models over the
//! real encrypted store and queue. The microphone is not used: a part is
//! written the way a recording writes it.

#[allow(dead_code)]
mod support;

use md_engine::{Engine, Event};
use md_store::{NewMeeting, NewSegment, NewTrack, Store};
use md_types::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use support::*;

const ANN: i16 = 20_000;
const BOB: i16 = 8_000;

fn microphone() -> Vec<NewTrack> {
    vec![NewTrack {
        label: "Microphone".into(),
        participant: None,
    }]
}

/// Writes sound to a track from `from_ms` on. Each entry is (ms, amplitude).
fn write(store: &Store, id: &str, track: &Track, from_ms: i64, sound: &[(u32, i16)]) -> i64 {
    let samples: Vec<i16> = sound
        .iter()
        .flat_map(|&(ms, level)| {
            (0..ms * 16).map(move |i| ((f64::from(i) * 0.2).sin() * f64::from(level)) as i16)
        })
        .collect();
    let mut writer = store.block_writer(id, &track.id).unwrap();
    for (i, block) in samples.chunks(160_000).enumerate() {
        let start_us = (from_ms + i as i64 * 10_000) * 1000;
        writer
            .write(PcmBlock {
                start_us,
                end_us: start_us + block.len() as i64 * 1_000 / 16,
                gap_before: false,
                samples: block.to_vec().into(),
            })
            .unwrap();
    }
    from_ms + samples.len() as i64 / 16
}

/// A meeting in which Ann speaks and then Bob, transcribed.
fn first_part(engine: &Engine) -> String {
    let new = NewMeeting {
        title: "Weekly".into(),
        origin: MeetingOrigin::Recorded,
        source_name: None,
        language: Some("en".into()),
        expected_speakers: None,
    };
    let store = &engine.store;
    let (meeting, tracks) = store
        .create_meeting(new, RecoveryPolicy::Recoverable, &microphone())
        .unwrap();
    let sound = [(1000, 0), (3000, ANN), (2000, 0), (3000, BOB), (1000, 0)];
    let end = write(store, &meeting.id, &tracks[0], 0, &sound);
    store.set_meeting_duration(&meeting.id, end).unwrap();
    store.finish_audio(&meeting.id).unwrap();
    engine.enqueue(&meeting.id).unwrap();
    let m = wait_for(engine, &meeting.id, finished);
    assert_eq!(m.status, MeetingStatus::Ready);
    meeting.id
}

/// Records a further part, in which Bob speaks first and then Ann.
fn second_part(engine: &Engine, id: &str) -> i64 {
    let store = &engine.store;
    let part = store
        .begin_part(id, RecoveryPolicy::Recoverable, &microphone())
        .unwrap();
    let sound = [(1000, 0), (3000, BOB), (2000, 0), (3000, ANN), (1000, 0)];
    let end = write(store, id, &part.tracks[0], part.starts_at_ms, &sound);
    store.set_meeting_duration(id, end).unwrap();
    store.finish_audio(id).unwrap();
    part.starts_at_ms
}

/// (speaker name, text, start in seconds) of every passage.
fn said(engine: &Engine, id: &str) -> Vec<(String, String, i64)> {
    let t = engine.store.transcript(id).unwrap();
    let name = |s: &Segment| {
        let speaker = t
            .speakers
            .iter()
            .find(|p| Some(&p.id) == s.speaker_id.as_ref());
        speaker.map_or("nobody".to_owned(), |p| p.name.clone())
    };
    let line = |s: &Segment| (name(s), s.text.clone(), s.start_ms / 1000);
    t.segments.iter().map(line).collect()
}

fn line(name: &str, text: &str, at: i64) -> (String, String, i64) {
    (name.into(), text.into(), at)
}

#[test]
fn a_further_part_is_added_and_its_voices_are_the_people_from_before() {
    let b = Bench::new();
    let engine = b.start(b.store());
    let id = first_part(&engine);
    let before = engine.store.transcript(&id).unwrap();
    assert_eq!(
        said(&engine, &id),
        [
            line("Speaker 1", "voice0 speaks.", 1),
            line("Speaker 2", "voice1 speaks.", 6)
        ]
    );
    // What a person corrected in the first part.
    engine
        .store
        .rename_speaker(&before.speakers[1].id, "Bo")
        .unwrap();
    engine
        .store
        .edit_segment(&before.segments[0].id, "Welcome.")
        .unwrap();
    let windows = b.fakes.transcribed.load(Ordering::SeqCst);

    let from = second_part(&engine, &id);
    assert_eq!(from, 10_000, "the time goes on where the meeting ended");
    engine.enqueue(&id).unwrap();
    let m = wait_for(&engine, &id, finished);
    assert_eq!(m.status, MeetingStatus::Ready);
    assert_eq!(m.duration_ms, 20_000);
    // Bob spoke first this time, and is still Bob.
    assert_eq!(
        said(&engine, &id),
        [
            line("Speaker 1", "Welcome.", 1),
            line("Bo", "voice1 speaks.", 6),
            line("Bo", "voice1 speaks.", 11),
            line("Speaker 1", "voice0 speaks.", 16),
        ]
    );
    let after = engine.store.transcript(&id).unwrap();
    assert_eq!(after.speakers.len(), 2);
    assert_eq!(after.segments[0].id, before.segments[0].id);
    assert_eq!(after.segments[1], before.segments[1]);
    assert_eq!(after.segments[2].track_index, 1);
    // Only the new part went through the speech model: as much as the first
    // part alone took, not both again.
    assert_eq!(b.fakes.transcribed.load(Ordering::SeqCst), 2 * windows);
    assert!(!engine.store.has_unwritten_part(&id).unwrap());
    // Undo takes back the corrections, never the part.
    assert!(engine.store.undo(&id).unwrap());
    assert!(engine.store.undo(&id).unwrap());
    assert!(!engine.store.undo(&id).unwrap());
    assert_eq!(
        said(&engine, &id)[0],
        line("Speaker 1", "voice0 speaks.", 1)
    );
    assert_eq!(said(&engine, &id).len(), 4);

    // With all its audio there, the whole meeting can be transcribed again.
    engine.enqueue(&id).unwrap();
    wait_for(&engine, &id, finished);
    let again = said(&engine, &id);
    assert_eq!(again.len(), 4);
    assert_eq!(
        (again[1].0.as_str(), again[2].0.as_str()),
        ("Speaker 2", "Speaker 2")
    );
    assert_eq!(again[0].0, again[3].0);
}

#[test]
fn without_the_earlier_audio_only_the_new_part_is_written_and_its_speakers_are_new() {
    let b = Bench::new();
    let engine = b.start(b.store());
    let id = first_part(&engine);
    let first = engine.store.transcript(&id).unwrap();
    engine
        .store
        .edit_segment(&first.segments[1].id, "Thanks, all.")
        .unwrap();
    engine.store.dispose_audio(&id).unwrap();
    let before = engine.store.transcript(&id).unwrap();
    // Nothing to transcribe again, and nothing is thrown away by trying.
    let refused = engine.enqueue(&id).unwrap_err();
    assert_eq!(refused.code, ErrorCode::AudioDisposed);

    second_part(&engine, &id);
    engine.enqueue(&id).unwrap();
    let m = wait_for(&engine, &id, finished);
    assert_eq!(m.status, MeetingStatus::Ready);
    assert_eq!(m.audio_state, AudioState::Available);
    assert_eq!(
        said(&engine, &id),
        [
            line("Speaker 1", "voice0 speaks.", 1),
            line("Speaker 2", "Thanks, all.", 6),
            line("Speaker 3", "voice1 speaks.", 11),
            line("Speaker 4", "voice0 speaks.", 16),
        ]
    );
    let after = engine.store.transcript(&id).unwrap();
    assert_eq!(after.segments[..2], before.segments[..]);
    assert_eq!(after.speakers[..2], before.speakers[..]);
    // A person can say that they are the same, and take it back.
    engine
        .store
        .merge_speakers(&after.speakers[3].id, &after.speakers[0].id)
        .unwrap();
    assert_eq!(said(&engine, &id)[3].0, "Speaker 1");
    assert!(engine.store.undo(&id).unwrap());
    assert_eq!(said(&engine, &id)[3].0, "Speaker 4");

    // The words of the first part can never be made again, so "transcribe
    // again" is refused instead of leaving only the second part.
    let refused = engine.enqueue(&id).unwrap_err();
    assert_eq!(refused.code, ErrorCode::AudioDisposed);
    assert_eq!(said(&engine, &id).len(), 4);
    // A passage of the part whose audio is gone says so instead of playing nothing.
    let old = engine.store.transcript(&id).unwrap().segments[0].id.clone();
    let gone = engine.passage_sound(&old).err().map(|e| e.code);
    assert_eq!(gone, Some(ErrorCode::AudioDisposed));
}

#[test]
fn without_a_model_for_voices_one_microphone_names_nobody() {
    let b = Bench::new();
    b.fakes.no_speaker_model.store(true, Ordering::SeqCst);
    let engine = b.start(b.store());
    let id = first_part(&engine);
    let before = said(&engine, &id);
    second_part(&engine, &id);
    engine.enqueue(&id).unwrap();
    wait_for(&engine, &id, finished);
    let all = said(&engine, &id);
    assert_eq!(all.len(), before.len() + 2);
    assert_eq!(all[..before.len()], before[..]);
    // One microphone tells nothing about who speaks, before or after.
    assert!(all.iter().all(|l| l.0 == "nobody"));
    assert!(engine.store.transcript(&id).unwrap().speakers.is_empty());
}

/// A call without a model for voices: the microphone is the person at the
/// Mac and the computer sound is the others, in every part.
#[test]
fn the_sides_of_a_call_stay_the_same_people_even_without_the_earlier_audio() {
    let b = Bench::new();
    b.fakes.no_speaker_model.store(true, Ordering::SeqCst);
    let engine = b.start(b.store());
    let store = &engine.store;
    let call = || {
        let mut tracks = microphone();
        tracks.push(NewTrack {
            label: COMPUTER_SOUND_NAME.into(),
            participant: None,
        });
        tracks
    };
    let new = NewMeeting {
        title: "Call".into(),
        origin: MeetingOrigin::Recorded,
        source_name: None,
        language: Some("en".into()),
        expected_speakers: None,
    };
    let (meeting, tracks) = store
        .create_meeting(new, RecoveryPolicy::Recoverable, &call())
        .unwrap();
    let id = meeting.id;
    let here = [(1000, 0), (3000, ANN), (6000, 0)];
    let there = [(6000, 0), (3000, BOB), (1000, 0)];
    write(store, &id, &tracks[0], 0, &here);
    let end = write(store, &id, &tracks[1], 0, &there);
    store.set_meeting_duration(&id, end).unwrap();
    store.finish_audio(&id).unwrap();
    engine.enqueue(&id).unwrap();
    wait_for(&engine, &id, finished);
    let before = said(&engine, &id);
    assert_eq!(
        before,
        [
            line("Speaker 1", "voice0 speaks.", 1),
            line("Speaker 2", "voice1 speaks.", 6)
        ]
    );
    store.dispose_audio(&id).unwrap();

    let part = store
        .begin_part(&id, RecoveryPolicy::Recoverable, &call())
        .unwrap();
    // The other side speaks first now.
    write(store, &id, &part.tracks[1], part.starts_at_ms, &here);
    let end = write(store, &id, &part.tracks[0], part.starts_at_ms, &there);
    store.set_meeting_duration(&id, end).unwrap();
    store.finish_audio(&id).unwrap();
    engine.enqueue(&id).unwrap();
    wait_for(&engine, &id, finished);
    let all = said(&engine, &id);
    assert_eq!(all[..2], before[..]);
    assert_eq!(
        all[2..],
        [
            line("Speaker 2", "voice0 speaks.", 11),
            line("Speaker 1", "voice1 speaks.", 16)
        ]
    );
}

#[test]
fn a_failed_part_keeps_everything_and_can_be_tried_again() {
    let b = Bench::new();
    let engine = b.start(b.store());
    let id = first_part(&engine);
    let before = said(&engine, &id);
    second_part(&engine, &id);
    *b.fakes.crash_after.lock().unwrap() = Some(0);
    let job = engine.enqueue(&id).unwrap();
    let m = wait_for(&engine, &id, finished);
    // The meeting still has its transcript, so it is not shown as failed.
    assert_ne!(m.status, MeetingStatus::Recording);
    assert_eq!(said(&engine, &id), before);
    assert!(engine.store.has_unwritten_part(&id).unwrap());
    let jobs = engine.store.jobs().unwrap();
    let failed = jobs.iter().find(|j| j.id == job.id).unwrap();
    assert_eq!(failed.state, JobState::Failed);
    assert!(failed.can_retry);

    // Its audio is not cleaned away meanwhile, whatever the setting.
    let mut settings = engine.store.settings().unwrap();
    settings.retention = RetentionPolicy::AfterTranscription;
    engine.store.save_settings(&settings).unwrap();
    engine.sweep(m.created_at_ms + 400 * 86_400_000).unwrap();
    assert!(engine.store.audio_is_whole(&id).unwrap());
    assert!(!engine.store.audio_can_go(&id).unwrap());

    *b.fakes.crash_after.lock().unwrap() = None;
    engine.retry(&job.id).unwrap();
    let m = wait_for(&engine, &id, |m| {
        finished(m) && m.audio_state == AudioState::Disposed
    });
    assert_eq!(m.status, MeetingStatus::Ready);
    assert_eq!(said(&engine, &id).len(), before.len() + 2);
    assert!(!engine.store.has_unwritten_part(&id).unwrap());
    // Written, so the audio goes as the setting says, both parts of it.
    assert_eq!(m.audio_state, AudioState::Disposed);
    assert_eq!(engine.store.sizes().unwrap().audio, 0);
}

#[test]
fn a_crash_while_recording_further_leaves_the_first_part_whole() {
    let b = Bench::new();
    let engine = b.start(b.store());
    let id = first_part(&engine);
    let before = said(&engine, &id);
    let part = engine
        .store
        .begin_part(&id, RecoveryPolicy::Recoverable, &microphone())
        .unwrap();
    let sound = [(1000, 0), (3000, BOB), (1000, 0)];
    write(
        &engine.store,
        &id,
        &part.tracks[0],
        part.starts_at_ms,
        &sound,
    );
    // Quit without stopping: the meeting is left as being recorded.
    engine.shutdown();
    drop(engine);

    let engine = b.start(b.store());
    let m = wait_for(&engine, &id, |m| {
        finished(m) && m.status != MeetingStatus::Recording
    });
    let m = match m.status {
        // Recovery leaves it for the person to start, as a first recording.
        MeetingStatus::Interrupted => {
            assert_eq!(said(&engine, &id), before);
            engine.enqueue(&id).unwrap();
            wait_for(&engine, &id, finished)
        }
        _ => m,
    };
    assert_eq!(m.status, MeetingStatus::Ready);
    assert_eq!(m.duration_ms, 15_000);
    let all = said(&engine, &id);
    assert_eq!(all[..2], before[..]);
    assert_eq!(all[2], line("Speaker 2", "voice1 speaks.", 11));
}

#[test]
fn a_crash_before_any_sound_puts_the_meeting_back() {
    let b = Bench::new();
    let engine = b.start(b.store());
    let id = first_part(&engine);
    let before = engine.store.meeting(&id).unwrap();
    engine
        .store
        .begin_part(&id, RecoveryPolicy::Recoverable, &microphone())
        .unwrap();
    engine.shutdown();
    drop(engine);

    let engine = b.start(b.store());
    assert_eq!(engine.store.meeting(&id).unwrap(), before);
    assert!(!engine.store.has_unwritten_part(&id).unwrap());
    assert_eq!(engine.store.tracks(&id).unwrap().len(), 1);
    assert_eq!(said(&engine, &id).len(), 2);
    assert!(engine
        .store
        .jobs()
        .unwrap()
        .iter()
        .all(|j| j.state == JobState::Completed));
}

/// As after a crash between saving the words and closing the job: the job
/// runs again and finds its part written.
#[test]
fn a_part_whose_words_were_saved_is_not_written_twice() {
    let b = Bench::new();
    let store = b.store();
    let (reader, done) = (store.clone(), Arc::new(AtomicBool::new(false)));
    let providers = Arc::new(FakeProviders(b.fakes.clone()));
    let engine = b.start_with(store, providers, move |e| {
        let thread = std::thread::current();
        let working = thread.name().is_some_and(|n| n.starts_with("processing"));
        if !working
            || !matches!(e, Event::JobsChanged)
            || !reader.jobs().is_ok_and(|j| j.len() == 2)
        {
            return;
        }
        let jobs = reader.jobs().unwrap();
        let Some(job) = jobs.iter().find(|j| j.state == JobState::Preparing) else {
            return;
        };
        if done.swap(true, Ordering::SeqCst) {
            return;
        }
        let words = NewSegment {
            track_index: 1,
            start_ms: 11_000,
            end_ms: 14_000,
            speaker: None,
            text: "Saved before.".into(),
            language: None,
            review: vec![],
        };
        reader
            .append_transcript(
                &job.id,
                &job.meeting_id,
                &[],
                &[words],
                &UsedModels::default(),
            )
            .unwrap();
    });
    let id = first_part(&engine);
    second_part(&engine, &id);
    let windows = b.fakes.transcribed.load(Ordering::SeqCst);
    engine.enqueue(&id).unwrap();
    let m = wait_for(&engine, &id, finished);
    assert_eq!(m.status, MeetingStatus::Ready);
    let all = said(&engine, &id);
    assert_eq!(all.len(), 3);
    assert_eq!(all[2], line("nobody", "Saved before.", 11));
    assert_eq!(b.fakes.transcribed.load(Ordering::SeqCst), windows);
    let jobs = engine.store.jobs().unwrap();
    assert!(jobs.iter().all(|j| j.state == JobState::Completed));
}

#[test]
fn nothing_else_is_recorded_into_a_meeting_that_cannot_go_on() {
    let b = Bench::new();
    let engine = b.start(b.store());
    let id = first_part(&engine);
    let source = b.wav("a.wav", &[(1000, 0), (3000, ANN), (1000, 0)]);
    let file = engine.import(&source, None, false).unwrap();
    wait_for(&engine, &file.id, finished);
    // Refused before any microphone is opened.
    let refused = engine.record_more(&file.id, &[]).unwrap_err();
    assert_eq!(refused.code, ErrorCode::InvalidInput);
    engine.store.trash_meeting(&id).unwrap();
    let refused = engine.record_more(&id, &[]).unwrap_err();
    assert_eq!(refused.code, ErrorCode::NotFound);
    assert!(engine.recording_status().is_none());
    assert_eq!(engine.store.tracks(&file.id).unwrap().len(), 1);
}
