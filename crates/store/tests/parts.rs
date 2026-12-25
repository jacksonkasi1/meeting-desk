//! Recording a finished meeting further: the audio of the new part, its key,
//! and its words behind a transcript that stays as it is.

mod common;

use common::*;
use md_store::{NewSegment, PartSpeaker};
use md_types::*;
use zeroize::Zeroizing;

const BLOCK_MS: i64 = 100;

/// A meeting that was recorded for 0.3 s and transcribed, at rest.
fn finished(f: &Fixture, policy: RecoveryPolicy) -> (String, Vec<Track>) {
    let (m, tracks) = f.meeting_with(policy, 1);
    write_blocks(&f.store, &m.id, &tracks[0], 3);
    f.store.set_meeting_duration(&m.id, 300).unwrap();
    f.store.finish_audio(&m.id).unwrap();
    let segments = [
        segment(0, Some(0), "Good morning everyone."),
        segment(100, Some(1), "Thanks for joining."),
    ];
    f.store
        .replace_transcript(&m.id, &speakers(2), &segments, &UsedModels::default())
        .unwrap();
    f.store
        .set_meeting_status(&m.id, MeetingStatus::Ready)
        .unwrap();
    (m.id, tracks)
}

fn microphone() -> Vec<md_store::NewTrack> {
    new_tracks(1)
}

/// Block `seq` of a part that starts at `from_ms`.
fn later_block(track: u32, seq: u64, from_ms: i64) -> PcmBlock {
    let start_us = (from_ms + seq as i64 * BLOCK_MS) * 1000;
    PcmBlock {
        start_us,
        end_us: start_us + BLOCK_MS * 1000,
        gap_before: false,
        samples: Zeroizing::new(pcm(track, seq)),
    }
}

fn record(f: &Fixture, id: &str, track: &Track, from_ms: i64, blocks: u64) {
    let mut writer = f.store.block_writer(id, &track.id).unwrap();
    for seq in 0..blocks {
        writer
            .write(later_block(track.index, seq, from_ms))
            .unwrap();
    }
}

/// Stops the recording of a part as the app does.
fn stop(f: &Fixture, id: &str, duration_ms: i64) {
    f.store.set_meeting_duration(id, duration_ms).unwrap();
    f.store.finish_audio(id).unwrap();
}

fn said(track: u32, start_ms: i64, speaker: Option<usize>, text: &str) -> NewSegment {
    NewSegment {
        track_index: track,
        ..segment(start_ms, speaker, text)
    }
}

fn wrapped_key(f: &Fixture, id: &str) -> Option<Vec<u8>> {
    let sql = "SELECT wrapped FROM audio_keys WHERE meeting_id = ?1";
    f.sql().query_row(sql, [id], |r| r.get(0)).ok()
}

fn texts(f: &Fixture, id: &str) -> Vec<String> {
    let transcript = f.store.transcript(id).unwrap();
    transcript.segments.into_iter().map(|s| s.text).collect()
}

#[test]
fn a_further_part_goes_on_new_tracks_under_the_same_key() {
    let f = Fixture::new();
    let (id, tracks) = finished(&f, RecoveryPolicy::Recoverable);
    let key = wrapped_key(&f, &id).unwrap();

    let part = f
        .store
        .begin_part(&id, RecoveryPolicy::Recoverable, &microphone())
        .unwrap();
    // After the last word, which ends later than the audio here.
    assert_eq!(part.starts_at_ms, 1100);
    assert_eq!(part.tracks.len(), 1);
    assert_eq!(
        part.tracks[0].index, 1,
        "never the number of an earlier track"
    );
    let meeting = f.store.meeting(&id).unwrap();
    assert_eq!(meeting.status, MeetingStatus::Recording);
    assert_eq!(
        (meeting.title.as_str(), meeting.duration_ms),
        ("Quarterly review", 300)
    );
    assert_eq!(
        wrapped_key(&f, &id).unwrap(),
        key,
        "the key is the same one"
    );

    // The first part is closed for good: a second writer could repeat a nonce.
    assert!(f.store.block_writer(&id, &tracks[0].id).is_err());
    record(&f, &id, &part.tracks[0], part.starts_at_ms, 4);
    stop(&f, &id, part.starts_at_ms + 400);

    let first = f.store.blocks(&id, 0).unwrap();
    let second = f.store.blocks(&id, 1).unwrap();
    assert_eq!((first.len(), second.len()), (3, 4));
    assert_eq!(second[0].start_us, 1_100_000);
    assert!(
        !second[0].gap_before,
        "the time between the parts is no gap"
    );
    for b in first {
        assert_eq!(*f.store.read_block(&id, 0, b.seq).unwrap(), pcm(0, b.seq));
    }
    for b in second {
        assert_eq!(*f.store.read_block(&id, 1, b.seq).unwrap(), pcm(1, b.seq));
    }
    assert!(f.store.audio_is_whole(&id).unwrap());
    let addition = f.store.unwritten_part(&id).unwrap().unwrap();
    assert_eq!(addition.new.len(), 1);
    assert_eq!(addition.new[0].index, 1);
    assert_eq!(addition.earlier.len(), 1);
    assert!(addition.earlier[0].1, "the earlier audio is still there");
    // Counted with the rest, and gone with the meeting.
    assert_eq!(f.store.sizes().unwrap().audio, 7 * (60 + 2 * 1600 + 16));
    f.store.delete_meeting(&id).unwrap();
    assert_eq!(f.store.sizes().unwrap().audio, 0);
    assert!(!f.store.audio_dir().join(&id).exists());
}

#[test]
fn a_block_of_one_part_does_not_open_as_one_of_another() {
    let f = Fixture::new();
    let (id, _) = finished(&f, RecoveryPolicy::Recoverable);
    let part = f
        .store
        .begin_part(&id, RecoveryPolicy::Recoverable, &microphone())
        .unwrap();
    record(&f, &id, &part.tracks[0], part.starts_at_ms, 3);
    stop(&f, &id, part.starts_at_ms + 300);
    // Same key, same block number, another track.
    std::fs::copy(f.block_file(&id, 0, 1), f.block_file(&id, 1, 1)).unwrap();
    assert_eq!(
        code(f.store.read_block(&id, 1, 1)),
        ErrorCode::AudioCorrupted
    );
    // A part that lost its end is noticed, each on its own.
    std::fs::remove_file(f.block_file(&id, 1, 2)).unwrap();
    f.sql()
        .execute(
            "DELETE FROM audio_chunks WHERE track_index = 1 AND seq = 2",
            [],
        )
        .unwrap();
    assert_eq!(code(f.store.blocks(&id, 1)), ErrorCode::AudioCorrupted);
    assert_eq!(f.store.blocks(&id, 0).unwrap().len(), 3);
}

#[test]
fn after_the_audio_was_erased_a_part_gets_a_new_key() {
    let f = Fixture::new();
    let (id, tracks) = finished(&f, RecoveryPolicy::Recoverable);
    let old = wrapped_key(&f, &id).unwrap();
    f.store.dispose_audio(&id).unwrap();
    assert!(wrapped_key(&f, &id).is_none());
    let before = f.store.transcript(&id).unwrap();

    let part = f
        .store
        .begin_part(&id, RecoveryPolicy::Recoverable, &microphone())
        .unwrap();
    let new = wrapped_key(&f, &id).unwrap();
    assert_ne!(new, old, "a destroyed key is never made again");
    assert_eq!(part.tracks[0].index, 1);
    record(&f, &id, &part.tracks[0], part.starts_at_ms, 2);
    stop(&f, &id, part.starts_at_ms + 200);

    let meeting = f.store.meeting(&id).unwrap();
    assert_eq!(meeting.audio_state, AudioState::Available);
    assert!(!f.store.audio_is_whole(&id).unwrap());
    assert!(
        f.store.blocks(&id, 0).unwrap().is_empty(),
        "nothing of it is left"
    );
    assert_eq!(
        code(f.store.read_block(&id, 0, 0)),
        ErrorCode::AudioCorrupted
    );
    assert!(f.store.block_writer(&id, &tracks[0].id).is_err());
    assert_eq!(*f.store.read_block(&id, 1, 0).unwrap(), pcm(1, 0));
    let addition = f.store.unwritten_part(&id).unwrap().unwrap();
    assert!(!addition.earlier[0].1);
    // The words of the first part are untouched.
    let after = f.store.transcript(&id).unwrap();
    assert_eq!(after.segments, before.segments);
    assert_eq!(after.speakers, before.speakers);

    // Erased again, both parts are without audio, and a third gets its own key.
    f.sql().execute("DELETE FROM unwritten_parts", []).unwrap();
    f.store
        .set_meeting_status(&id, MeetingStatus::Ready)
        .unwrap();
    f.store.dispose_audio(&id).unwrap();
    assert!(!f.store.audio_dir().join(&id).exists());
    let third = f
        .store
        .begin_part(&id, RecoveryPolicy::Recoverable, &microphone())
        .unwrap();
    assert_eq!(third.tracks[0].index, 2);
    let newest = wrapped_key(&f, &id).unwrap();
    assert!(newest != old && newest != new);
    let addition = f.store.unwritten_part(&id).unwrap().unwrap();
    assert!(addition.earlier.iter().all(|t| !t.1));
}

#[test]
fn a_key_that_was_only_in_memory_is_not_missed() {
    let f = Fixture::new();
    let (id, _) = finished(&f, RecoveryPolicy::MemoryOnly);
    let old_file = f.block_file(&id, 0, 0);
    assert!(old_file.exists());
    // After a restart the key is gone, and the files can never be opened.
    let f = f.reopen();
    assert_eq!(
        f.store.meeting(&id).unwrap().audio_state,
        AudioState::KeyLost
    );

    let part = f
        .store
        .begin_part(&id, RecoveryPolicy::MemoryOnly, &microphone())
        .unwrap();
    assert!(!old_file.exists(), "what could never be opened is removed");
    assert_eq!(
        f.count("SELECT count(*) FROM audio_keys"),
        0,
        "never stored"
    );
    record(&f, &id, &part.tracks[0], part.starts_at_ms, 1);
    assert_eq!(*f.store.read_block(&id, 1, 0).unwrap(), pcm(1, 0));
    // Its words are not written yet, so quitting would lose them.
    assert_eq!(f.store.lost_on_exit().unwrap(), 1);
}

#[test]
fn only_a_finished_meeting_that_was_recorded_here_goes_on() {
    let f = Fixture::new();
    let (id, _) = finished(&f, RecoveryPolicy::Recoverable);
    let begin = |id: &str| {
        f.store
            .begin_part(id, RecoveryPolicy::Recoverable, &microphone())
    };
    for status in [
        MeetingStatus::Recording,
        MeetingStatus::Queued,
        MeetingStatus::Processing,
        MeetingStatus::Failed,
        MeetingStatus::Interrupted,
        MeetingStatus::Cancelled,
    ] {
        f.store.set_meeting_status(&id, status).unwrap();
        assert_eq!(code(begin(&id)), ErrorCode::InvalidState, "{status:?}");
    }
    f.store
        .set_meeting_status(&id, MeetingStatus::Completed)
        .unwrap();
    // A job that waits or runs reads the audio.
    let job = f.store.enqueue(&id).unwrap();
    assert_eq!(code(begin(&id)), ErrorCode::InvalidState);
    let done = md_store::JobUpdate {
        state: Some(JobState::Completed),
        ..Default::default()
    };
    f.store.update_job(&job.id, done).unwrap();
    assert_eq!(
        code(f.store.begin_part(&id, RecoveryPolicy::Recoverable, &[])),
        ErrorCode::InvalidInput
    );

    f.store.trash_meeting(&id).unwrap();
    assert_eq!(code(begin(&id)), ErrorCode::NotFound);
    f.store.restore_meeting(&id).unwrap();

    let file = md_store::NewMeeting {
        origin: MeetingOrigin::Imported,
        ..new_meeting("A file")
    };
    let (added, _) = f
        .store
        .create_meeting(file, RecoveryPolicy::Recoverable, &new_tracks(1))
        .unwrap();
    f.store
        .set_meeting_status(&added.id, MeetingStatus::Ready)
        .unwrap();
    assert_eq!(code(begin(&added.id)), ErrorCode::InvalidInput);

    // Nothing was changed by any of the refusals.
    assert_eq!(f.store.tracks(&id).unwrap().len(), 1);
    assert!(!f.store.has_unwritten_part(&id).unwrap());
    begin(&id).unwrap();
    assert_eq!(
        code(begin(&id)),
        ErrorCode::InvalidState,
        "it is being recorded"
    );
}

#[test]
fn a_part_with_nothing_recorded_changes_nothing() {
    let f = Fixture::new();
    let (id, _) = finished(&f, RecoveryPolicy::Recoverable);
    f.store
        .set_meeting_status(&id, MeetingStatus::Completed)
        .unwrap();
    let before = (
        f.store.meeting(&id).unwrap(),
        f.store.transcript(&id).unwrap(),
    );
    let key = wrapped_key(&f, &id);

    let part = f
        .store
        .begin_part(&id, RecoveryPolicy::Recoverable, &microphone())
        .unwrap();
    // Other microphones were chosen, and still nothing was heard.
    let more = f.store.add_tracks(&id, &new_tracks(2)).unwrap();
    assert_eq!(more[1].index, 3);
    drop(f.store.block_writer(&id, &part.tracks[0].id).unwrap());
    assert!(f.store.drop_part(&id).unwrap());

    let after = (
        f.store.meeting(&id).unwrap(),
        f.store.transcript(&id).unwrap(),
    );
    assert_eq!(after.0, before.0);
    assert_eq!(after.1.segments, before.1.segments);
    assert_eq!(wrapped_key(&f, &id), key);
    assert!(!f.store.has_unwritten_part(&id).unwrap());
    assert_eq!(f.store.blocks(&id, 0).unwrap().len(), 3);
    assert!(f.store.audio_can_go(&id).unwrap());

    // The same when the audio was gone: no key is left behind for nothing.
    f.store.dispose_audio(&id).unwrap();
    let before = f.store.meeting(&id).unwrap();
    f.store
        .begin_part(&id, RecoveryPolicy::Recoverable, &microphone())
        .unwrap();
    assert!(wrapped_key(&f, &id).is_some());
    assert!(f.store.drop_part(&id).unwrap());
    assert_eq!(f.store.meeting(&id).unwrap(), before);
    assert!(wrapped_key(&f, &id).is_none());
    assert!(!f.store.audio_dir().join(&id).exists());
    assert_eq!(f.store.tracks(&id).unwrap().len(), 1);
}

#[test]
fn a_track_that_held_audio_is_never_taken_away() {
    let f = Fixture::new();
    let (id, _) = finished(&f, RecoveryPolicy::Recoverable);
    let part = f
        .store
        .begin_part(&id, RecoveryPolicy::Recoverable, &microphone())
        .unwrap();
    record(&f, &id, &part.tracks[0], part.starts_at_ms, 1);
    let unused = f.store.add_tracks(&id, &new_tracks(1)).unwrap();
    assert_eq!(unused[0].index, 2);
    // Its number sealed a block, so it stays, and its words are still owed.
    assert!(!f.store.drop_part(&id).unwrap());
    let tracks = f.store.tracks(&id).unwrap();
    assert_eq!(tracks.iter().map(|t| t.index).collect::<Vec<_>>(), [0, 1]);
    assert!(f.store.has_unwritten_part(&id).unwrap());
    assert_eq!(f.store.meeting(&id).unwrap().status, MeetingStatus::Ready);
    // Nothing takes its audio away meanwhile.
    assert!(!f.store.audio_can_go(&id).unwrap());
    // One more part comes after it, never in its place.
    let next = f
        .store
        .begin_part(&id, RecoveryPolicy::Recoverable, &microphone())
        .unwrap();
    assert_eq!(next.tracks[0].index, 2);
    assert!(f.store.block_writer(&id, &part.tracks[0].id).is_err());
    let addition = f.store.unwritten_part(&id).unwrap().unwrap();
    assert_eq!(addition.new.len(), 2, "both parts wait for their words");
}

#[test]
fn microphones_can_change_in_a_further_part_and_not_after_it() {
    let f = Fixture::new();
    let (id, _) = finished(&f, RecoveryPolicy::Recoverable);
    assert_eq!(
        code(f.store.add_tracks(&id, &new_tracks(1))),
        ErrorCode::InvalidState
    );
    let part = f
        .store
        .begin_part(&id, RecoveryPolicy::Recoverable, &microphone())
        .unwrap();
    record(&f, &id, &part.tracks[0], part.starts_at_ms, 1);
    let other = f.store.add_tracks(&id, &new_tracks(1)).unwrap();
    record(&f, &id, &other[0], part.starts_at_ms + 100, 1);
    stop(&f, &id, part.starts_at_ms + 200);
    assert_eq!(
        code(f.store.add_tracks(&id, &new_tracks(1))),
        ErrorCode::InvalidState
    );
    let addition = f.store.unwritten_part(&id).unwrap().unwrap();
    assert_eq!(addition.new.len(), 2);
    assert_eq!(
        f.count("SELECT count(DISTINCT part) FROM meeting_tracks"),
        2
    );
}

#[test]
fn a_crash_in_a_further_part_is_repaired_and_leaves_the_first_whole() {
    let f = Fixture::new();
    let (id, _) = finished(&f, RecoveryPolicy::Recoverable);
    let part = f
        .store
        .begin_part(&id, RecoveryPolicy::Recoverable, &microphone())
        .unwrap();
    record(&f, &id, &part.tracks[0], part.starts_at_ms, 4);
    // The crash: one row was not saved, one file is half written, and the
    // recording was never finished.
    f.sql()
        .execute(
            "DELETE FROM audio_chunks WHERE track_index = 1 AND seq = 3",
            [],
        )
        .unwrap();
    let half = f
        .store
        .audio_dir()
        .join(&id)
        .join(".t001-0000000004.mdab.part");
    std::fs::write(&half, b"half a block").unwrap();

    let f = f.reopen();
    let r = f.store.recover_audio(&id).unwrap();
    assert_eq!(r.blocks, 4, "only the blocks of the new part are counted");
    assert_eq!(r.duration_ms, part.starts_at_ms + 400);
    assert_eq!(r.problems.len(), 1, "{:?}", r.problems);
    assert!(!half.exists());
    assert_eq!(f.store.blocks(&id, 1).unwrap().len(), 4);
    assert_eq!(f.store.blocks(&id, 0).unwrap().len(), 3);
    assert!(f.store.has_unwritten_part(&id).unwrap());
    assert_eq!(texts(&f, &id).len(), 2);

    // What was written down about the first part still stands: a loss there
    // is noticed, and recovering the new part does not make it look whole.
    std::fs::remove_file(f.block_file(&id, 0, 2)).unwrap();
    f.sql()
        .execute(
            "DELETE FROM audio_chunks WHERE track_index = 0 AND seq = 2",
            [],
        )
        .unwrap();
    f.store.recover_audio(&id).unwrap();
    assert_eq!(code(f.store.blocks(&id, 0)), ErrorCode::AudioCorrupted);
    assert_eq!(f.store.blocks(&id, 1).unwrap().len(), 4);
}

#[test]
fn a_crash_before_anything_was_saved_keeps_the_length() {
    let f = Fixture::new();
    let (id, _) = finished(&f, RecoveryPolicy::Recoverable);
    f.store.dispose_audio(&id).unwrap();
    f.store
        .begin_part(&id, RecoveryPolicy::Recoverable, &microphone())
        .unwrap();
    let f = f.reopen();
    let r = f.store.recover_audio(&id).unwrap();
    assert_eq!((r.blocks, r.duration_ms), (0, 300));
    assert!(f.store.drop_part(&id).unwrap());
    let meeting = f.store.meeting(&id).unwrap();
    assert_eq!(meeting.status, MeetingStatus::Ready);
    assert_eq!(meeting.audio_state, AudioState::Disposed);
    assert_eq!(meeting.duration_ms, 300);
}

/// Records and stops a part, and returns the job that is to write it.
fn recorded_part(f: &Fixture, id: &str) -> (Track, Job) {
    let part = f
        .store
        .begin_part(id, RecoveryPolicy::Recoverable, &microphone())
        .unwrap();
    record(f, id, &part.tracks[0], part.starts_at_ms, 2);
    stop(f, id, part.starts_at_ms + 200);
    let job = f.store.enqueue(id).unwrap();
    (part.tracks[0].clone(), job)
}

#[test]
fn the_words_of_a_part_come_after_a_transcript_that_stays_as_it_is() {
    let f = Fixture::new();
    let (id, _) = finished(&f, RecoveryPolicy::Recoverable);
    let first = f.store.transcript(&id).unwrap();
    let (ana, ben) = (first.speakers[0].id.clone(), first.speakers[1].id.clone());
    f.store
        .edit_segment(&first.segments[0].id, "Good morning, team.")
        .unwrap();
    f.store.rename_speaker(&ana, "Ana").unwrap();

    let (track, job) = recorded_part(&f, &id);
    assert!(!f.store.part_is_written(&job.id).unwrap());
    let people = [
        PartSpeaker::Known(ana.clone()),
        PartSpeaker::New("Speaker 3".into()),
    ];
    let words = [
        said(track.index, 1200, Some(1), "Sorry I am late."),
        said(track.index, 1100, Some(0), "Shall we go on?"),
        said(track.index, 1300, None, "Mm."),
    ];
    let models = UsedModels {
        speech: Some(used("small")),
        speaker: None,
    };
    // A passage on a track of the first part is refused, and nothing is saved.
    let wrong = [said(0, 1100, Some(0), "Not here.")];
    let refused = f
        .store
        .append_transcript(&job.id, &id, &people, &wrong, &models);
    assert_eq!(code(refused), ErrorCode::InvalidInput);
    assert_eq!(texts(&f, &id).len(), 2);
    assert_eq!(f.store.transcript(&id).unwrap().speakers.len(), 2);

    f.store
        .append_transcript(&job.id, &id, &people, &words, &models)
        .unwrap();
    assert!(f.store.part_is_written(&job.id).unwrap());
    assert!(!f.store.has_unwritten_part(&id).unwrap());
    let all = f.store.transcript(&id).unwrap();
    assert_eq!(
        texts(&f, &id),
        [
            "Good morning, team.",
            "Thanks for joining.",
            "Shall we go on?",
            "Sorry I am late.",
            "Mm."
        ]
    );
    // Every passage of the first part is the same one, corrections included.
    assert_eq!(all.segments[0].id, first.segments[0].id);
    assert!(all.segments[0].edited);
    assert_eq!(all.segments[1], first.segments[1]);
    let names: Vec<_> = all.speakers.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Ana", "Speaker 2", "Speaker 3"]);
    assert_eq!(all.segments[2].speaker_id.as_ref(), Some(&ana));
    assert_eq!(
        all.segments[3].speaker_id.as_ref(),
        Some(&all.speakers[2].id)
    );
    assert_eq!(all.segments[4].speaker_id, None);
    assert_eq!(all.meeting.speech_model.as_deref(), Some("small"));

    // Written once: the same job run again adds nothing.
    let again = f
        .store
        .append_transcript(&job.id, &id, &people, &words, &models);
    assert_eq!(code(again), ErrorCode::InvalidState);
    assert_eq!(texts(&f, &id).len(), 5);

    // Undo still reverses the corrections of the first part, one by one.
    assert!(all.can_undo);
    assert!(f.store.undo(&id).unwrap());
    assert_eq!(
        f.store.transcript(&id).unwrap().speakers[0].name,
        "Speaker 1"
    );
    assert!(f.store.undo(&id).unwrap());
    assert_eq!(texts(&f, &id)[0], "Good morning everyone.");
    assert!(!f.store.undo(&id).unwrap());
    assert_eq!(texts(&f, &id).len(), 5, "the new part is no edit to undo");

    // New corrections work on both parts alike.
    let now = f.store.transcript(&id).unwrap();
    f.store.merge_speakers(&now.speakers[2].id, &ben).unwrap();
    f.store.edit_segment(&now.segments[4].id, "Yes.").unwrap();
    let merged = f.store.transcript(&id).unwrap();
    assert_eq!(merged.speakers.len(), 2);
    assert_eq!(merged.segments[3].speaker_id.as_ref(), Some(&ben));
    assert!(f.store.undo(&id).unwrap());
    assert!(f.store.undo(&id).unwrap());
    assert_eq!(f.store.transcript(&id).unwrap().speakers.len(), 3);

    let labels: Vec<_> = f
        .store
        .list_transcript_versions(&id)
        .unwrap()
        .into_iter()
        .map(|v| (v.label, v.segment_count))
        .collect();
    assert_eq!(labels[0].0, "Edited text");
    assert!(labels.contains(&("Recorded more".into(), 5)));
    assert_eq!(labels.last().unwrap(), &("Original transcript".into(), 2));
}

#[test]
fn a_speaker_who_was_merged_away_meanwhile_is_not_written_to() {
    let f = Fixture::new();
    let (id, _) = finished(&f, RecoveryPolicy::Recoverable);
    let first = f.store.transcript(&id).unwrap();
    let (ana, ben) = (first.speakers[0].id.clone(), first.speakers[1].id.clone());
    let (track, job) = recorded_part(&f, &id);
    f.store.merge_speakers(&ana, &ben).unwrap();
    let words = [said(track.index, 1100, Some(0), "Shall we go on?")];
    let stale = [PartSpeaker::Known(ana)];
    let models = UsedModels::default();
    let refused = f
        .store
        .append_transcript(&job.id, &id, &stale, &words, &models);
    assert_eq!(code(refused), ErrorCode::InvalidState);
    assert!(
        f.store.has_unwritten_part(&id).unwrap(),
        "it can be tried again"
    );
    let people = [PartSpeaker::Known(ben)];
    f.store
        .append_transcript(&job.id, &id, &people, &words, &models)
        .unwrap();
    assert_eq!(texts(&f, &id).len(), 3);
}

#[test]
fn an_earlier_version_does_not_take_away_what_was_recorded_later() {
    let f = Fixture::new();
    let (id, _) = finished(&f, RecoveryPolicy::Recoverable);
    let first = f.store.transcript(&id).unwrap();
    let ana = first.speakers[0].id.clone();
    f.store
        .edit_segment(&first.segments[0].id, "Good morning, team.")
        .unwrap();
    f.store.rename_speaker(&ana, "Ana").unwrap();
    let original = f.store.list_transcript_versions(&id).unwrap();
    let original = original.last().unwrap().id.clone();
    // Restored before the meeting goes on: undoing that comes later.
    f.store.restore_transcript_version(&id, &original).unwrap();
    assert_eq!(texts(&f, &id)[0], "Good morning everyone.");

    let (track, job) = recorded_part(&f, &id);
    let people = [
        PartSpeaker::Known(ana.clone()),
        PartSpeaker::New("Speaker 3".into()),
    ];
    let words = [
        said(track.index, 1100, Some(0), "Shall we go on?"),
        said(track.index, 1200, Some(1), "Sorry I am late."),
    ];
    f.store
        .append_transcript(&job.id, &id, &people, &words, &UsedModels::default())
        .unwrap();

    // Undoing the restore brings the corrections back and keeps the part.
    assert!(f.store.undo(&id).unwrap());
    let now = f.store.transcript(&id).unwrap();
    assert_eq!(
        texts(&f, &id),
        [
            "Good morning, team.",
            "Thanks for joining.",
            "Shall we go on?",
            "Sorry I am late."
        ]
    );
    let names: Vec<_> = now.speakers.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Ana", "Speaker 2", "Speaker 3"]);
    assert_eq!(now.segments[2].speaker_id.as_ref(), Some(&ana));
    let colors: Vec<_> = now.speakers.iter().map(|s| s.color).collect();
    assert_eq!(colors, [0, 1, 2]);

    // The same for the original, which was saved before the part existed and
    // does not say how many parts it holds.
    f.sql()
        .execute(
            "UPDATE transcript_versions SET snapshot = json_remove(snapshot, '$.parts')
             WHERE is_original = 1",
            [],
        )
        .unwrap();
    f.store.restore_transcript_version(&id, &original).unwrap();
    assert_eq!(
        texts(&f, &id),
        [
            "Good morning everyone.",
            "Thanks for joining.",
            "Shall we go on?",
            "Sorry I am late."
        ]
    );
    let restored = f.store.transcript(&id).unwrap();
    let names: Vec<_> = restored.speakers.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Speaker 1", "Speaker 2", "Speaker 3"]);
    // The version itself is shown as it was, without the later part.
    let shown = f.store.transcript_version(&id, &original).unwrap();
    assert_eq!(shown.segments.len(), 2);
    // A version saved after the part holds it, and restoring it is exact.
    let versions = f.store.list_transcript_versions(&id).unwrap();
    let with_part = versions
        .iter()
        .find(|v| v.label == "Recorded more")
        .unwrap();
    assert_eq!(with_part.segment_count, 4);
    f.store
        .restore_transcript_version(&id, &with_part.id)
        .unwrap();
    assert_eq!(texts(&f, &id).len(), 4);
    assert_eq!(texts(&f, &id)[0], "Good morning everyone.");
}

#[test]
fn a_merge_in_an_earlier_version_is_followed_by_the_later_part() {
    let f = Fixture::new();
    let (id, _) = finished(&f, RecoveryPolicy::Recoverable);
    let first = f.store.transcript(&id).unwrap();
    let (ana, ben) = (first.speakers[0].id.clone(), first.speakers[1].id.clone());
    f.store.merge_speakers(&ben, &ana).unwrap();
    let merged = f.store.list_transcript_versions(&id).unwrap()[0].id.clone();
    f.store.undo(&id).unwrap();

    let (track, job) = recorded_part(&f, &id);
    let people = [PartSpeaker::Known(ben.clone())];
    let words = [said(track.index, 1100, Some(0), "Shall we go on?")];
    f.store
        .append_transcript(&job.id, &id, &people, &words, &UsedModels::default())
        .unwrap();
    // In that version Ben is Ana, so his later words are hers too.
    f.store.restore_transcript_version(&id, &merged).unwrap();
    let now = f.store.transcript(&id).unwrap();
    assert_eq!(now.speakers.len(), 1);
    assert!(now
        .segments
        .iter()
        .all(|s| s.speaker_id.as_ref() == Some(&ana)));
    assert_eq!(now.segments.len(), 3);
}

#[test]
fn audio_whose_words_are_not_written_is_kept_and_counted() {
    let f = Fixture::new();
    let (id, _) = finished(&f, RecoveryPolicy::Recoverable);
    assert!(f.store.audio_can_go(&id).unwrap());
    let (track, job) = recorded_part(&f, &id);
    let failed = md_store::JobUpdate {
        state: Some(JobState::Failed),
        ..Default::default()
    };
    f.store.update_job(&job.id, failed).unwrap();
    f.store
        .set_meeting_status(&id, MeetingStatus::Ready)
        .unwrap();
    // At rest, with a transcript, and still not to be cleaned away.
    assert!(!f.store.audio_can_go(&id).unwrap());
    let held = f.store.holdings().unwrap();
    assert_eq!(held.audio.bytes, 5 * (60 + 2 * 1600 + 16));
    assert_eq!((held.audio.meetings, held.audio.kept), (0, 1));

    // Trying again is the same job, and it writes the part once.
    let again = f.store.enqueue(&id).unwrap();
    assert_eq!((again.id.as_str(), again.attempt), (job.id.as_str(), 2));
    let words = [said(track.index, 1100, None, "Shall we go on?")];
    f.store
        .append_transcript(&again.id, &id, &[], &words, &UsedModels::default())
        .unwrap();
    let done = md_store::JobUpdate {
        state: Some(JobState::Completed),
        ..Default::default()
    };
    f.store.update_job(&again.id, done).unwrap();
    assert!(f.store.audio_can_go(&id).unwrap());
    f.store.dispose_audio(&id).unwrap();
    assert_eq!(f.store.sizes().unwrap().audio, 0);
    assert_eq!(texts(&f, &id).len(), 3);
}
