mod common;

use common::*;
use md_store::*;
use md_types::*;
use std::collections::HashSet;
use std::sync::Arc;

const MARKER: &str = "zebra-marker-वित्तीय";

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// Searches the raw bytes of every file, WAL and shm included, while the
/// store is open and again after it closes.
#[test]
fn no_file_holds_plaintext() {
    let f = Fixture::new();
    let new = NewMeeting {
        source_name: Some(MARKER.into()),
        ..new_meeting(MARKER)
    };
    let tracks = [NewTrack {
        label: MARKER.into(),
        participant: Some(MARKER.into()),
    }];
    let (m, tracks) = f
        .store
        .create_meeting(new, RecoveryPolicy::Recoverable, &tracks)
        .unwrap();
    write_blocks(&f.store, &m.id, &tracks[0], 4);
    f.store
        .replace_transcript(
            &m.id,
            &[NewSpeaker {
                name: MARKER.into(),
            }],
            &[segment(0, Some(0), MARKER)],
            &UsedModels::default(),
        )
        .unwrap();
    let id = f.store.transcript(&m.id).unwrap().segments[0].id.clone();
    f.store
        .edit_segment(&id, &format!("{MARKER} edited"))
        .unwrap();
    f.store
        .save_notes_document(&m.id, &document(&[paragraph(MARKER)]))
        .unwrap();
    f.store
        .add_note_file(&m.id, &format!("{MARKER}.txt"), MARKER.into())
        .unwrap();
    let note = f.store.new_quick_note().unwrap();
    for (base, text) in [MARKER.to_owned(), format!("{MARKER} again")]
        .iter()
        .enumerate()
    {
        let doc = document(&[paragraph(text)]);
        f.store
            .save_quick_note(&note, &doc, base as u32, true)
            .unwrap();
    }
    f.store
        .add_quick_note_file(&note, &format!("{MARKER}.txt"), MARKER.into())
        .unwrap();
    let ask = AssistantAsk {
        conversation_id: None,
        text: MARKER.into(),
        scope: AssistantScope::All,
        focus: None,
    };
    f.store.ask_question(&ask).unwrap();
    f.store
        .set_voice_key(VoiceService::Deepgram, Some(MARKER))
        .unwrap();
    let job = f.store.enqueue(&m.id).unwrap();
    f.store
        .save_checkpoint(&job.id, "stt", "0", MARKER.as_bytes())
        .unwrap();

    let audio: Vec<u8> = pcm(0, 0)[100..116]
        .iter()
        .flat_map(|s| s.to_le_bytes())
        .collect();
    let database_key = f.secrets.get("database-key").unwrap().unwrap();
    let wrapping_key = f.secrets.get("audio-wrapping-key").unwrap().unwrap();
    let search = |dir: &std::path::Path| {
        let mut seen = HashSet::new();
        for path in files_under(dir).into_iter().filter(|p| p.is_file()) {
            let bytes = std::fs::read(&path).unwrap();
            for needle in [
                &MARKER.as_bytes()[..12],
                MARKER.as_bytes(),
                &audio,
                &database_key,
                &wrapping_key,
                b"SQLite format 3",
            ] {
                assert!(!contains(&bytes, needle), "plaintext in {path:?}");
            }
            if !bytes.is_empty() {
                seen.insert(
                    path.extension()
                        .unwrap_or_default()
                        .to_str()
                        .unwrap()
                        .to_owned(),
                );
            }
        }
        seen
    };
    let seen = search(&f.data());
    for kind in ["db", "db-wal", "db-shm", "mdab"] {
        assert!(seen.contains(kind), "{kind} was not checked");
    }
    let Fixture { dir, store, .. } = f;
    drop(store);
    search(&dir.path().join("data"));
}

#[test]
fn a_wrong_or_missing_key_is_refused_and_not_replaced() {
    let f = Fixture::new();
    f.meeting(1);
    let data = f.data();
    let Fixture {
        dir: _dir,
        secrets,
        store,
    } = f;
    drop(store);
    let wrong = Arc::new(MemorySecretStore::new());
    wrong.set("database-key", &[7; 32]).unwrap();
    assert_eq!(code(Store::open(&data, wrong)), ErrorCode::Encryption);
    let empty = Arc::new(MemorySecretStore::new());
    assert_eq!(
        code(Store::open(&data, empty.clone())),
        ErrorCode::Encryption
    );
    assert!(empty.get("database-key").unwrap().is_none());
    let store = Store::open(&data, secrets).unwrap();
    assert_eq!(
        store.list_meetings(&MeetingQuery::default()).unwrap().len(),
        1
    );
}

/// SQLCipher must use the system's CommonCrypto, not a bundled library.
#[cfg(target_os = "macos")]
#[test]
fn database_settings() {
    let f = Fixture::new();
    let db = f.sql();
    let text = |pragma: &str| {
        db.query_row(&format!("PRAGMA {pragma}"), [], |r| r.get::<_, String>(0))
            .unwrap()
    };
    assert_eq!(text("cipher_provider"), "commoncrypto");
    assert!(!text("cipher_version").is_empty());
    assert_eq!(text("journal_mode"), "wal");
}

#[test]
fn one_store_per_directory() {
    let f = Fixture::new();
    assert_eq!(
        code(Store::open(&f.data(), f.secrets.clone())),
        ErrorCode::InvalidState
    );
}

#[test]
fn a_newer_schema_is_refused() {
    let f = Fixture::new();
    f.sql().pragma_update(None, "user_version", 999).unwrap();
    let data = f.data();
    let Fixture {
        dir: _dir,
        secrets,
        store,
    } = f;
    drop(store);
    let error = Store::open(&data, secrets).err().unwrap();
    assert_eq!(error.code, ErrorCode::InvalidState);
    assert!(error.action.unwrap().contains("Update"));
}

#[test]
fn a_job_is_claimed_once() {
    let f = Fixture::new();
    let queued: Vec<String> = (0..20)
        .map(|_| f.store.enqueue(&f.meeting(1).0.id).unwrap().id)
        .collect();
    let claimed: Vec<String> = std::thread::scope(|s| {
        let workers: Vec<_> = (0..8)
            .map(|_| {
                let store = f.store.clone();
                s.spawn(move || {
                    let mut mine = vec![];
                    while let Some(job) = store.claim_next().unwrap() {
                        assert_eq!(job.state, JobState::Preparing);
                        mine.push(job.id);
                    }
                    mine
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().unwrap())
            .collect()
    });
    assert_eq!(claimed.len(), 20);
    assert_eq!(
        claimed.iter().collect::<HashSet<_>>(),
        queued.iter().collect()
    );
}

#[test]
fn jobs_run_in_order_and_finished_ones_stay_finished() {
    let f = Fixture::new();
    let (a, b) = (f.meeting(1).0, f.meeting(1).0);
    let job = f.store.enqueue(&a.id).unwrap();
    assert_eq!(f.store.enqueue(&a.id).unwrap().id, job.id);
    f.store.enqueue(&b.id).unwrap();
    assert_eq!(
        f.store.requeue(&job.id).unwrap_err().code,
        ErrorCode::InvalidState
    );
    assert_eq!(f.store.claim_next().unwrap().unwrap().id, job.id);

    let failure = AppError::new(ErrorCode::WorkerCrashed, "stopped");
    f.store
        .update_job(
            &job.id,
            JobUpdate {
                progress: Some(Some(0.5)),
                remaining_ms: Some(Some(9)),
                error: Some(Some(failure)),
                add_elapsed_ms: Some(5),
                ..Default::default()
            },
        )
        .unwrap();
    f.store
        .update_job(
            &job.id,
            JobUpdate {
                state: Some(JobState::Failed),
                add_elapsed_ms: Some(7),
                ..Default::default()
            },
        )
        .unwrap();
    let now = f.store.job(&job.id).unwrap();
    assert_eq!(
        (
            now.progress,
            now.remaining_ms,
            now.elapsed_ms,
            now.can_retry
        ),
        (Some(0.5), Some(9), 12, true)
    );
    assert_eq!(now.error.unwrap().code, ErrorCode::WorkerCrashed);
    let revive = JobUpdate {
        state: Some(JobState::Transcribing),
        ..Default::default()
    };
    assert_eq!(
        code(f.store.update_job(&job.id, revive)),
        ErrorCode::InvalidState
    );

    f.store
        .save_checkpoint(&job.id, "stt", "0", b"kept")
        .unwrap();
    f.store.requeue(&job.id).unwrap();
    let again = f.store.job(&job.id).unwrap();
    assert_eq!(
        (
            again.state,
            again.attempt,
            again.error.is_none(),
            again.progress
        ),
        (JobState::Queued, 2, true, None)
    );
    assert_eq!(
        f.store
            .checkpoint(&job.id, "stt", "0")
            .unwrap()
            .unwrap()
            .as_slice(),
        b"kept"
    );
    // The other meeting was first in line by then.
    assert_eq!(f.store.claim_next().unwrap().unwrap().meeting_id, b.id);
    f.store.claim_next().unwrap().unwrap();
    assert!(f.store.claim_next().unwrap().is_none());

    f.store
        .update_job(
            &job.id,
            JobUpdate {
                state: Some(JobState::Completed),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(code(f.store.requeue(&job.id)), ErrorCode::InvalidState);
    assert_ne!(f.store.enqueue(&a.id).unwrap().id, job.id);
}

#[test]
fn checkpoints_and_interruptions_survive_a_restart() {
    let f = Fixture::new();
    let running = f.store.enqueue(&f.meeting(1).0.id).unwrap();
    f.store.claim_next().unwrap();
    f.store
        .set_meeting_status(&running.meeting_id, MeetingStatus::Processing)
        .unwrap();
    let waiting = f.store.enqueue(&f.meeting(1).0.id).unwrap();
    f.store
        .set_meeting_status(&waiting.meeting_id, MeetingStatus::Queued)
        .unwrap();
    let recording = f.meeting(1).0;
    let done = f.meeting(1).0;
    f.store
        .set_meeting_status(&done.id, MeetingStatus::Ready)
        .unwrap();
    for (key, value) in [("10", "a"), ("9", "b"), ("10", "c")] {
        f.store
            .save_checkpoint(&running.id, "stt", key, value.as_bytes())
            .unwrap();
    }
    f.store
        .save_checkpoint(&running.id, "other", "x", b"y")
        .unwrap();

    let f = f.reopen();
    assert_eq!(f.store.interrupted_on_startup().unwrap(), 1);
    assert_eq!(f.store.interrupted_on_startup().unwrap(), 0);
    let status = |id: &str| f.store.meeting(id).unwrap().status;
    assert_eq!(status(&running.meeting_id), MeetingStatus::Interrupted);
    // Left for `recover_audio`.
    assert_eq!(status(&recording.id), MeetingStatus::Recording);
    assert_eq!(status(&waiting.meeting_id), MeetingStatus::Queued);
    assert_eq!(status(&done.id), MeetingStatus::Ready);
    assert_eq!(
        f.store.job(&running.id).unwrap().state,
        JobState::Interrupted
    );
    let saved: Vec<_> = f
        .store
        .checkpoints(&running.id, "stt")
        .unwrap()
        .into_iter()
        .map(|(k, v)| (k, v.to_vec()))
        .collect();
    assert_eq!(
        saved,
        [
            ("10".to_owned(), b"c".to_vec()),
            ("9".to_owned(), b"b".to_vec())
        ]
    );
    f.store.clear_checkpoints(&running.id).unwrap();
    assert!(f
        .store
        .checkpoint(&running.id, "other", "x")
        .unwrap()
        .is_none());
}

#[test]
fn an_unfinished_import_can_be_retried_without_audio() {
    let f = Fixture::new();
    let new = NewMeeting {
        origin: MeetingOrigin::Imported,
        ..new_meeting("Import")
    };
    let (m, _) = f
        .store
        .create_meeting(new, RecoveryPolicy::MemoryOnly, &[])
        .unwrap();
    let job = f.store.enqueue(&m.id).unwrap();
    f.store.claim_next().unwrap();
    f.store
        .save_checkpoint(&job.id, "import", "source", b"{}")
        .unwrap();
    let f = f.reopen();
    f.store.interrupted_on_startup().unwrap();
    assert_eq!(
        f.store.meeting(&m.id).unwrap().audio_state,
        AudioState::KeyLost
    );
    assert!(f.store.job(&job.id).unwrap().can_retry);
    f.store.requeue(&job.id).unwrap();
    f.store.claim_next().unwrap();
    f.store.clear_checkpoints(&job.id).unwrap();
    f.store
        .update_job(
            &job.id,
            JobUpdate {
                state: Some(JobState::Failed),
                ..Default::default()
            },
        )
        .unwrap();
    assert!(!f.store.job(&job.id).unwrap().can_retry);
    assert_eq!(code(f.store.requeue(&job.id)), ErrorCode::Encryption);
}

#[test]
fn deleting_a_meeting_leaves_only_the_audit_event() {
    let f = Fixture::new();
    let (m, tracks) = f.meeting(1);
    let (kept, _) = f.meeting(1);
    write_blocks(&f.store, &m.id, &tracks[0], 1);
    f.store
        .replace_transcript(
            &m.id,
            &speakers(2),
            &[segment(0, Some(0), "one")],
            &UsedModels::default(),
        )
        .unwrap();
    let t = f.store.transcript(&m.id).unwrap();
    f.store
        .merge_speakers(&t.speakers[0].id, &t.speakers[1].id)
        .unwrap();
    let job = f.store.enqueue(&m.id).unwrap();
    f.store.save_checkpoint(&job.id, "stt", "0", b"x").unwrap();
    f.store.delete_meeting(&m.id).unwrap();

    assert!(!f.store.audio_dir().join(&m.id).exists());
    for table in [
        "audio_chunks",
        "processing_jobs",
        "processing_checkpoints",
        "speakers",
        "transcript_segments",
        "transcript_revisions",
        "pending_removals",
    ] {
        assert_eq!(
            f.count(&format!("SELECT count(*) FROM {table}")),
            0,
            "{table}"
        );
    }
    for table in ["meetings", "meeting_tracks", "audio_keys"] {
        assert_eq!(
            f.count(&format!("SELECT count(*) FROM {table}")),
            1,
            "{table}"
        );
    }
    assert_eq!(
        f.count("SELECT count(*) FROM audit_events WHERE kind = 'meeting_deleted'"),
        1
    );
    assert_eq!(code(f.store.meeting(&m.id)), ErrorCode::NotFound);
    assert_eq!(code(f.store.delete_meeting(&m.id)), ErrorCode::NotFound);
    assert!(f.store.meeting(&kept.id).is_ok());
}

#[test]
fn search_covers_titles_and_transcripts_in_every_script() {
    let f = Fixture::new();
    let make = |title: &str, texts: &[&str]| {
        let (m, _) = f
            .store
            .create_meeting(
                new_meeting(title),
                RecoveryPolicy::Recoverable,
                &new_tracks(1),
            )
            .unwrap();
        let segments: Vec<_> = texts
            .iter()
            .enumerate()
            .map(|(i, t)| segment(i as i64 * 1000, None, t))
            .collect();
        f.store
            .replace_transcript(&m.id, &[], &segments, &UsedModels::default())
            .unwrap();
        m.id
    };
    let english = make(
        "Budget REVIEW",
        &[
            "Growth was 100% this year",
            "a_b and Growth again",
            "nothing",
        ],
    );
    let hindi = make("बैठक", &["आज हम क\u{93c}र्ज की समीक्षा करेंगे"]);
    let tamil = make("கூட்டம்", &["கடன் கொள்கை பற்றி பேசுவோம்"]);
    let find = |text: &str| {
        let query = MeetingQuery {
            text: Some(text.into()),
            ..Default::default()
        };
        f.store
            .list_meetings(&query)
            .unwrap()
            .into_iter()
            .map(|i| (i.meeting.id, i.match_count, i.match_excerpt))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        find("growth"),
        [(english.clone(), 2, Some("Growth was 100% this year".into()))]
    );
    assert_eq!(find("budget review"), [(english.clone(), 0, None)]);
    assert_eq!(
        find("\u{958}र्ज")[0],
        (
            hindi.clone(),
            1,
            Some("आज हम क\u{93c}र्ज की समीक्षा करेंगे".into())
        )
    );
    assert_eq!(find("बैठक")[0].0, hindi);
    assert_eq!(
        find("க\u{bc6}\u{bbe}ள்கை")[0],
        (tamil.clone(), 1, Some("கடன் கொள்கை பற்றி பேசுவோம்".into()))
    );
    assert_eq!(find("கூட்டம்")[0].0, tamil);
    // Wildcards and quotes are ordinary characters.
    assert_eq!(find("%").len(), 1);
    assert_eq!(find("a_b")[0].1, 1);
    assert!(find("a%b").is_empty() && find("axb").is_empty() && find("' OR 1=1 --").is_empty());
    assert_eq!(find("  ").len(), 3);
    f.store.rename_meeting(&english, "Straße").unwrap();
    assert_eq!(find("STRAßE").len(), 1);
    assert!(find("budget").is_empty());
}

#[test]
fn list_filters_by_status_and_date() {
    let f = Fixture::new();
    let (a, b) = (f.meeting(1).0, f.meeting(1).0);
    f.store
        .set_meeting_status(&a.id, MeetingStatus::Completed)
        .unwrap();
    f.sql()
        .execute(
            "UPDATE meetings SET created_at_ms = 1000 WHERE id = ?1",
            [&a.id],
        )
        .unwrap();
    f.store.enqueue(&b.id).unwrap();
    let ids = |q: MeetingQuery| {
        f.store
            .list_meetings(&q)
            .unwrap()
            .into_iter()
            .map(|i| i.meeting.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(MeetingQuery::default()), [&*b.id, &*a.id]);
    assert_eq!(
        ids(MeetingQuery {
            statuses: vec![MeetingStatus::Completed],
            ..Default::default()
        }),
        [&*a.id]
    );
    assert_eq!(
        ids(MeetingQuery {
            to_ms: Some(1000),
            ..Default::default()
        }),
        [&*a.id]
    );
    assert_eq!(
        ids(MeetingQuery {
            from_ms: Some(1001),
            ..Default::default()
        }),
        [&*b.id]
    );
    let items = f.store.list_meetings(&MeetingQuery::default()).unwrap();
    assert!(items[0].job.is_some() && items[1].job.is_none());
}

#[test]
fn meeting_details_can_be_changed() {
    let f = Fixture::new();
    let (m, _) = f.meeting(2);
    assert_eq!(
        (m.status, m.track_count, m.speaker_count),
        (MeetingStatus::Recording, 2, 0)
    );
    f.store.rename_meeting(&m.id, "  Board  ").unwrap();
    f.store.set_meeting_duration(&m.id, 5000).unwrap();
    let models = UsedModels {
        speech: Some(used("speech")),
        speaker: Some(used("speaker")),
    };
    f.store
        .replace_transcript(&m.id, &[], &[], &models)
        .unwrap();
    f.store.audit("checked", Some(&m.id), "count=1").unwrap();
    let f = f.reopen();
    let now = f.store.meeting(&m.id).unwrap();
    assert_eq!((now.title.as_str(), now.duration_ms), ("Board", 5000));
    assert_eq!(
        (now.speech_model.as_deref(), now.speaker_model.as_deref()),
        (Some("speech"), Some("speaker"))
    );
    assert_eq!(
        code(f.store.rename_meeting(&m.id, " ")),
        ErrorCode::InvalidInput
    );
    assert_eq!(
        code(f.store.rename_meeting("nope", "x")),
        ErrorCode::NotFound
    );
    assert_eq!(f.store.settings().unwrap(), Settings::default());
}

/// Two changes at the same time: neither may bring back what the other one
/// replaced, above all not the access of AI apps.
#[test]
fn settings_changed_at_the_same_time_all_stay() {
    let f = Fixture::new();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            for _ in 0..50 {
                f.store
                    .change_settings(|s| s.floating.live_words = !s.floating.live_words)
                    .unwrap();
            }
        });
        scope.spawn(|| {
            for n in 1..=50 {
                let saved = f.store.change_settings(|s| s.speech_model = n.to_string());
                assert_eq!(saved.unwrap().speech_model, n.to_string());
                assert_eq!(f.store.settings().unwrap().speech_model, n.to_string());
            }
        });
    });
    assert_eq!(f.store.settings().unwrap().speech_model, "50");
}

#[test]
fn each_voice_service_keeps_its_own_key_until_it_is_removed() {
    let f = Fixture::new();
    let (deepgram, openai) = (VoiceService::Deepgram, VoiceService::OpenAi);
    assert!(f.store.voice_key(deepgram).unwrap().is_none());
    f.store.set_voice_key(deepgram, Some("one")).unwrap();
    f.store.set_voice_key(openai, Some("two")).unwrap();
    f.store.set_voice_key(deepgram, Some("three")).unwrap();
    let f = f.reopen();
    let key = |s| f.store.voice_key(s).unwrap().map(|k| k.to_string());
    assert_eq!(key(deepgram).as_deref(), Some("three"));
    // Settings go to the page, a key never does.
    let settings = serde_json::to_string(&f.store.settings().unwrap()).unwrap();
    assert!(!settings.contains("three"));
    f.store.set_voice_key(deepgram, None).unwrap();
    f.store.set_voice_key(deepgram, None).unwrap();
    assert_eq!((key(deepgram), key(openai).as_deref()), (None, Some("two")));
}
