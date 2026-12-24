mod common;

use common::*;
use md_store::*;
use md_types::*;
use std::fs;
use std::os::unix::fs::PermissionsExt;

#[test]
fn round_trip_over_reopen() {
    let f = Fixture::new();
    let (m, tracks) = f.meeting(2);
    f.store.check_encryption(&m.id).unwrap();
    for t in &tracks {
        write_blocks(&f.store, &m.id, t, 3);
    }
    f.store.finish_audio(&m.id).unwrap();
    let f = f.reopen();
    assert!(f.store.audio_available(&m.id).unwrap());
    for t in &tracks {
        let blocks = f.store.blocks(&m.id, t.index).unwrap();
        assert_eq!(blocks.iter().map(|b| b.seq).collect::<Vec<_>>(), [0, 1, 2]);
        assert_eq!(
            (blocks[2].start_us, blocks[2].end_us, blocks[2].samples),
            (200_000, 300_000, 1600)
        );
        for b in blocks {
            assert_eq!(
                *f.store.read_block(&m.id, t.index, b.seq).unwrap(),
                pcm(t.index, b.seq)
            );
        }
    }
    let on_disk: u64 = files_under(&f.store.audio_dir().join(&m.id))
        .iter()
        .map(|p| p.metadata().unwrap().len())
        .sum();
    assert_eq!(f.store.sizes().unwrap().audio, on_disk);
    assert!(f.store.sizes().unwrap().database > 0);
    assert!(f.store.free_bytes().unwrap() > 0);
}

#[test]
fn missing_swapped_truncated_and_changed_files_are_detected() {
    let f = Fixture::new();
    let (m, tracks) = f.meeting(2);
    let (other, other_tracks) = f.meeting(1);
    for t in &tracks {
        write_blocks(&f.store, &m.id, t, 5);
    }
    write_blocks(&f.store, &other.id, &other_tracks[0], 1);
    f.store.finish_audio(&m.id).unwrap();
    let file = |track, seq| f.block_file(&m.id, track, seq);
    let read = |track, seq| code(f.store.read_block(&m.id, track, seq));

    // Reordered within a track, across tracks and across meetings.
    let (a, b) = (fs::read(file(0, 0)).unwrap(), fs::read(file(0, 1)).unwrap());
    fs::write(file(0, 0), &b).unwrap();
    fs::write(file(0, 1), &a).unwrap();
    assert_eq!(read(0, 0), ErrorCode::AudioCorrupted);
    assert_eq!(read(0, 1), ErrorCode::AudioCorrupted);
    fs::write(file(1, 0), &a).unwrap();
    assert_eq!(read(1, 0), ErrorCode::AudioCorrupted);
    fs::copy(f.block_file(&other.id, 0, 0), file(1, 1)).unwrap();
    assert_eq!(read(1, 1), ErrorCode::AudioCorrupted);

    let whole = fs::read(file(0, 2)).unwrap();
    fs::write(file(0, 2), &whole[..whole.len() - 1]).unwrap();
    assert_eq!(read(0, 2), ErrorCode::AudioCorrupted);
    let mut changed = fs::read(file(0, 3)).unwrap();
    changed[100] ^= 1;
    fs::write(file(0, 3), changed).unwrap();
    assert_eq!(read(0, 3), ErrorCode::AudioCorrupted);
    fs::remove_file(file(0, 4)).unwrap();
    assert_eq!(read(0, 4), ErrorCode::AudioCorrupted);
    assert!(f.store.read_block(&m.id, 1, 4).is_ok());
}

#[test]
fn a_shortened_block_list_is_detected() {
    let f = Fixture::new();
    let (m, tracks) = f.meeting(1);
    write_blocks(&f.store, &m.id, &tracks[0], 3);
    f.store.finish_audio(&m.id).unwrap();
    f.sql()
        .execute("DELETE FROM audio_chunks WHERE seq = 2", [])
        .unwrap();
    assert_eq!(code(f.store.blocks(&m.id, 0)), ErrorCode::AudioCorrupted);
    f.sql()
        .execute("DELETE FROM audio_chunks WHERE seq = 0", [])
        .unwrap();
    assert_eq!(code(f.store.blocks(&m.id, 0)), ErrorCode::AudioCorrupted);
    assert_eq!(code(f.store.blocks(&m.id, 7)), ErrorCode::InvalidInput);
}

/// Two different blocks with one number would share a nonce.
#[test]
fn block_numbers_are_never_reused() {
    let f = Fixture::new();
    let (m, tracks) = f.meeting(3);
    let store = &f.store;
    write_blocks(store, &m.id, &tracks[0], 1);
    assert_eq!(
        code(store.block_writer(&m.id, &tracks[0].id)),
        ErrorCode::InvalidState
    );

    // Two writers opened before either wrote.
    let mut first = store.block_writer(&m.id, &tracks[1].id).unwrap();
    let mut second = store.block_writer(&m.id, &tracks[1].id).unwrap();
    first.write(pcm_block(1, 0)).unwrap();
    assert_eq!(code(second.write(pcm_block(1, 0))), ErrorCode::InvalidState);

    // A failed write ends the writer, and the existing file is untouched.
    let mut third = store.block_writer(&m.id, &tracks[2].id).unwrap();
    fs::write(f.block_file(&m.id, 2, 0), b"existing").unwrap();
    assert!(third.write(pcm_block(2, 0)).is_err());
    assert_eq!(fs::read(f.block_file(&m.id, 2, 0)).unwrap(), b"existing");
    fs::remove_file(f.block_file(&m.id, 2, 0)).unwrap();
    assert_eq!(code(third.write(pcm_block(2, 0))), ErrorCode::InvalidState);
    drop(third);
    assert!(store.block_writer(&m.id, &tracks[2].id).is_err());

    store.finish_audio(&m.id).unwrap();
    assert!(first.write(pcm_block(1, 1)).is_err());
}

#[test]
fn an_empty_block_passes_its_gap_on() {
    let f = Fixture::new();
    let (m, tracks) = f.meeting(1);
    let mut w = f.store.block_writer(&m.id, &tracks[0].id).unwrap();
    w.write(PcmBlock {
        gap_before: true,
        samples: vec![].into(),
        ..pcm_block(0, 0)
    })
    .unwrap();
    w.write(pcm_block(0, 0)).unwrap();
    w.write(pcm_block(0, 1)).unwrap();
    let gaps: Vec<bool> = f
        .store
        .blocks(&m.id, 0)
        .unwrap()
        .iter()
        .map(|b| b.gap_before)
        .collect();
    assert_eq!(gaps, [true, false]);
}

#[test]
fn recovery_adopts_files_and_reports_damage() {
    let f = Fixture::new();
    let (m, tracks) = f.meeting(2);
    for t in &tracks {
        write_blocks(&f.store, &m.id, t, 6);
    }
    // Crash after the rename and before the row, plus an unfinished file.
    f.sql()
        .execute("DELETE FROM audio_chunks WHERE seq >= 4", [])
        .unwrap();
    let part = f
        .store
        .audio_dir()
        .join(&m.id)
        .join(".t000-0000000006.mdab.part");
    fs::write(&part, b"half a block").unwrap();
    // Track 1 also lost a block with a row and one without.
    fs::remove_file(f.block_file(&m.id, 1, 1)).unwrap();
    fs::remove_file(f.block_file(&m.id, 1, 4)).unwrap();
    // A forged name must not be believed.
    fs::write(f.block_file(&m.id, 0, 9_999_999_999), b"forged").unwrap();

    let f = f.reopen();
    let r = f.store.recover_audio(&m.id).unwrap();
    assert_eq!((r.blocks, r.duration_ms), (10, 600));
    assert_eq!(r.problems.len(), 3, "{:?}", r.problems);
    assert!(!part.exists());
    assert_eq!(f.store.meeting(&m.id).unwrap().duration_ms, 600);
    assert_eq!(f.store.blocks(&m.id, 0).unwrap().len(), 6);
    let second = f.store.blocks(&m.id, 1).unwrap();
    assert_eq!(
        second
            .iter()
            .map(|b| (b.seq, b.gap_before))
            .collect::<Vec<_>>(),
        [(0, false), (2, true), (3, false), (5, true)]
    );
    for b in second {
        assert_eq!(*f.store.read_block(&m.id, 1, b.seq).unwrap(), pcm(1, b.seq));
    }
    assert_eq!(
        code(f.store.read_block(&m.id, 1, 1)),
        ErrorCode::AudioCorrupted
    );
    // Recovery can be repeated, and nothing more can be recorded.
    assert_eq!(f.store.recover_audio(&m.id).unwrap().blocks, 10);
    assert!(f.store.block_writer(&m.id, &tracks[0].id).is_err());
}

#[test]
fn recovery_of_an_intact_meeting_has_no_problems() {
    let f = Fixture::new();
    let (m, tracks) = f.meeting(1);
    let mut w = f.store.block_writer(&m.id, &tracks[0].id).unwrap();
    w.write(pcm_block(0, 0)).unwrap();
    assert_eq!(code(f.store.recover_audio(&m.id)), ErrorCode::InvalidState);
    drop(w);
    let r = f.store.recover_audio(&m.id).unwrap();
    assert_eq!(
        r,
        RecoveredAudio {
            duration_ms: 100,
            blocks: 1,
            problems: vec![]
        }
    );
}

#[test]
fn memory_only_keys_are_never_stored_and_are_lost_on_restart() {
    let f = Fixture::new();
    let (m, tracks) = f.meeting_with(RecoveryPolicy::MemoryOnly, 1);
    write_blocks(&f.store, &m.id, &tracks[0], 1);
    assert!(f.store.read_block(&m.id, 0, 0).is_ok());
    assert_eq!(f.count("SELECT count(*) FROM audio_keys"), 0);
    assert!(f.secrets.get("audio-wrapping-key").unwrap().is_none());
    let f = f.reopen();
    assert_eq!(
        f.store.meeting(&m.id).unwrap().audio_state,
        AudioState::KeyLost
    );
    assert!(!f.store.audio_available(&m.id).unwrap());
    let error = f.store.recover_audio(&m.id).unwrap_err();
    assert_eq!(error.code, ErrorCode::Encryption);
    assert!(error.message.contains("cannot be recovered"));
    assert_eq!(code(f.store.enqueue(&m.id)), ErrorCode::Encryption);
    f.store.dispose_audio(&m.id).unwrap();
    assert_eq!(
        f.store.meeting(&m.id).unwrap().audio_state,
        AudioState::Disposed
    );
}

#[test]
fn a_missing_wrapping_key_is_reported_and_not_replaced() {
    let f = Fixture::new();
    let (m, tracks) = f.meeting(1);
    write_blocks(&f.store, &m.id, &tracks[0], 1);
    f.secrets.delete("audio-wrapping-key").unwrap();
    let f = f.reopen();
    assert_eq!(code(f.store.read_block(&m.id, 0, 0)), ErrorCode::Encryption);
    assert_eq!(code(f.store.check_encryption(&m.id)), ErrorCode::Encryption);
    assert!(f
        .store
        .create_meeting(new_meeting("x"), RecoveryPolicy::Recoverable, &[])
        .is_err());
    assert!(f.secrets.get("audio-wrapping-key").unwrap().is_none());
}

#[test]
fn disposal_destroys_audio_and_keeps_the_transcript() {
    for policy in [RecoveryPolicy::Recoverable, RecoveryPolicy::MemoryOnly] {
        let f = Fixture::new();
        let (m, tracks) = f.meeting_with(policy, 1);
        write_blocks(&f.store, &m.id, &tracks[0], 2);
        f.store.finish_audio(&m.id).unwrap();
        f.store
            .replace_transcript(
                &m.id,
                &speakers(1),
                &[segment(0, Some(0), "kept words")],
                &UsedModels::default(),
            )
            .unwrap();
        let wrapped: Option<Vec<u8>> = f
            .sql()
            .query_row("SELECT wrapped FROM audio_keys", [], |r| r.get(0))
            .ok();
        assert_eq!(wrapped.is_some(), policy == RecoveryPolicy::Recoverable);
        let saved = fs::read(f.block_file(&m.id, 0, 0)).unwrap();

        f.store.dispose_audio(&m.id).unwrap();
        f.store.dispose_audio(&m.id).unwrap();
        let check = |f: &Fixture| {
            assert_eq!(
                f.store.meeting(&m.id).unwrap().audio_state,
                AudioState::Disposed
            );
            assert_eq!(
                code(f.store.read_block(&m.id, 0, 0)),
                ErrorCode::AudioDisposed
            );
            assert_eq!(code(f.store.blocks(&m.id, 0)), ErrorCode::AudioDisposed);
            assert_eq!(code(f.store.recover_audio(&m.id)), ErrorCode::AudioDisposed);
            assert_eq!(
                code(f.store.block_writer(&m.id, &tracks[0].id)),
                ErrorCode::InvalidState
            );
            assert_eq!(code(f.store.enqueue(&m.id)), ErrorCode::AudioDisposed);
            assert!(!f.store.audio_available(&m.id).unwrap());
            assert_eq!(
                f.store.transcript(&m.id).unwrap().segments[0].text,
                "kept words"
            );
            f.store.verify_transcript(&m.id, 1).unwrap();
        };
        check(&f);
        assert!(!f.store.audio_dir().join(&m.id).exists());
        assert_eq!(f.count("SELECT count(*) FROM audio_keys"), 0);
        assert_eq!(
            f.count(
                "SELECT count(*) FROM audit_events WHERE kind = 'audio_disposed' AND detail = ''"
            ),
            1
        );

        // Bringing a file back does not bring the audio back.
        fs::create_dir(f.store.audio_dir().join(&m.id)).unwrap();
        fs::write(f.block_file(&m.id, 0, 0), saved).unwrap();
        check(&f.reopen());
    }
}

#[test]
fn disposal_reaches_a_live_writer() {
    let f = Fixture::new();
    let (m, tracks) = f.meeting(1);
    let mut w = f.store.block_writer(&m.id, &tracks[0].id).unwrap();
    w.write(pcm_block(0, 0)).unwrap();
    f.store.dispose_audio(&m.id).unwrap();
    assert_eq!(code(w.write(pcm_block(0, 1))), ErrorCode::AudioDisposed);
}

#[test]
fn failed_disposal_is_recorded_and_can_be_retried() {
    let f = Fixture::new();
    let drive = f.dir.path().join("drive");
    fs::create_dir(&drive).unwrap();
    f.store.set_audio_dir(Some(&drive)).unwrap();
    let (m, tracks) = f.meeting(1);
    write_blocks(&f.store, &m.id, &tracks[0], 1);
    let away = f.dir.path().join("unplugged");
    fs::rename(&drive, &away).unwrap();
    assert_eq!(
        code(f.store.dispose_audio(&m.id)),
        ErrorCode::StorageUnavailable
    );
    assert_eq!(
        f.store.meeting(&m.id).unwrap().audio_state,
        AudioState::DisposalFailed
    );
    assert_eq!(f.count("SELECT count(*) FROM audio_keys"), 0);
    assert_eq!(
        code(f.store.read_block(&m.id, 0, 0)),
        ErrorCode::AudioDisposed
    );
    fs::rename(&away, &drive).unwrap();
    f.store.dispose_audio(&m.id).unwrap();
    assert_eq!(
        f.store.meeting(&m.id).unwrap().audio_state,
        AudioState::Disposed
    );
}

#[test]
fn a_missing_drive_is_reported_and_never_replaced() {
    let f = Fixture::new();
    let (home, home_tracks) = f.meeting(1);
    write_blocks(&f.store, &home.id, &home_tracks[0], 1);
    let drive = f.dir.path().join("drive");
    assert_eq!(
        code(f.store.set_audio_dir(Some(&drive))),
        ErrorCode::StorageUnavailable
    );
    fs::create_dir(&drive).unwrap();
    f.store.set_audio_dir(Some(&drive)).unwrap();
    assert!(f.store.audio_dir().starts_with(&drive));
    let mut settings = f.store.settings().unwrap();
    assert_eq!(settings.storage_path.as_deref(), drive.to_str());
    settings.storage_path = None;
    settings.max_concurrent_jobs = 2;
    f.store.save_settings(&settings).unwrap();

    let f = f.reopen();
    assert_eq!(
        f.store.settings().unwrap().storage_path.as_deref(),
        drive.to_str()
    );
    assert_eq!(f.store.settings().unwrap().max_concurrent_jobs, 2);
    let (m, tracks) = f.meeting(1);
    let mut w = f.store.block_writer(&m.id, &tracks[0].id).unwrap();
    w.write(pcm_block(0, 0)).unwrap();
    assert!(f.block_file(&m.id, 0, 0).starts_with(&drive));

    let away = f.dir.path().join("unplugged");
    fs::rename(&drive, &away).unwrap();
    assert!(!f.store.storage_available());
    assert_eq!(
        code(w.write(pcm_block(0, 1))),
        ErrorCode::StorageUnavailable
    );
    drop(w);
    assert_eq!(
        code(f.store.read_block(&m.id, 0, 0)),
        ErrorCode::StorageUnavailable
    );
    assert_eq!(
        code(f.store.recover_audio(&m.id)),
        ErrorCode::StorageUnavailable
    );
    assert_eq!(code(f.store.free_bytes()), ErrorCode::StorageUnavailable);
    let refused = f.store.create_meeting(
        new_meeting("x"),
        RecoveryPolicy::Recoverable,
        &new_tracks(1),
    );
    assert_eq!(code(refused), ErrorCode::StorageUnavailable);
    assert!(!drive.exists());
    // Each meeting remembers its own location.
    assert!(f.store.read_block(&home.id, 0, 0).is_ok());

    // Deleting works offline; the files go when the drive is back.
    f.store.delete_meeting(&m.id).unwrap();
    fs::rename(&away, &drive).unwrap();
    let folder = f.store.audio_dir().join(&m.id);
    assert!(folder.exists());
    let f = f.reopen();
    assert!(!folder.exists());
    assert_eq!(f.count("SELECT count(*) FROM pending_removals"), 0);
    f.store.set_audio_dir(None).unwrap();
    assert!(f.store.audio_dir().starts_with(f.data()));
}

#[test]
fn reset_starts_over_with_a_new_key() {
    let f = Fixture::new();
    let new = NewMeeting {
        origin: MeetingOrigin::Imported,
        ..new_meeting("Import")
    };
    let (m, tracks) = f
        .store
        .create_meeting(new, RecoveryPolicy::Recoverable, &[])
        .unwrap();
    assert!(tracks.is_empty());
    f.store
        .replace_transcript(
            &m.id,
            &speakers(1),
            &[segment(0, Some(0), "older")],
            &UsedModels::default(),
        )
        .unwrap();
    let first = f
        .store
        .reset_audio(&m.id, RecoveryPolicy::Recoverable, &new_tracks(2))
        .unwrap();
    assert_eq!(f.store.tracks(&m.id).unwrap(), first);
    let mut old_writer = f.store.block_writer(&m.id, &first[0].id).unwrap();
    old_writer.write(pcm_block(0, 0)).unwrap();
    let old_file = fs::read(f.block_file(&m.id, 0, 0)).unwrap();

    let second = f
        .store
        .reset_audio(&m.id, RecoveryPolicy::Recoverable, &new_tracks(1))
        .unwrap();
    assert_eq!(f.store.tracks(&m.id).unwrap(), second);
    assert!(!f.block_file(&m.id, 0, 0).exists());
    assert!(f.store.blocks(&m.id, 0).unwrap().is_empty());
    assert!(old_writer.write(pcm_block(0, 1)).is_err());
    drop(old_writer);
    write_blocks(&f.store, &m.id, &second[0], 1);
    // The same samples at the same position: only a new key changes the file.
    assert_ne!(fs::read(f.block_file(&m.id, 0, 0)).unwrap(), old_file);
    fs::write(f.block_file(&m.id, 0, 0), old_file).unwrap();
    assert_eq!(
        code(f.store.read_block(&m.id, 0, 0)),
        ErrorCode::AudioCorrupted
    );
    assert_eq!(f.store.transcript(&m.id).unwrap().segments[0].text, "older");

    // A lost memory-only key can be replaced too.
    f.store
        .reset_audio(&m.id, RecoveryPolicy::MemoryOnly, &new_tracks(1))
        .unwrap();
    assert_eq!(f.count("SELECT count(*) FROM audio_keys"), 0);
    let f = f.reopen();
    assert_eq!(
        f.store.meeting(&m.id).unwrap().audio_state,
        AudioState::KeyLost
    );
    let tracks = f
        .store
        .reset_audio(&m.id, RecoveryPolicy::MemoryOnly, &new_tracks(1))
        .unwrap();
    write_blocks(&f.store, &m.id, &tracks[0], 1);
    assert!(f.store.read_block(&m.id, 0, 0).is_ok());
}

#[test]
fn only_the_user_can_open_the_files() {
    let f = Fixture::new();
    let (m, tracks) = f.meeting(1);
    write_blocks(&f.store, &m.id, &tracks[0], 1);
    let mode = |p: &std::path::Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&f.data()), 0o700);
    let mut names = vec![];
    for path in files_under(&f.data()) {
        assert_eq!(
            mode(&path),
            if path.is_dir() { 0o700 } else { 0o600 },
            "{path:?}"
        );
        names.push(path.file_name().unwrap().to_str().unwrap().to_owned());
    }
    for expected in [
        "meeting-desk.db",
        "meeting-desk.db-wal",
        "meeting-desk.db-shm",
        ".metadata_never_index",
    ] {
        assert!(names.iter().any(|n| n == expected), "{expected}");
    }
}

/// Real full-disk and unmount errors, on a small disk image.
#[cfg(target_os = "macos")]
#[test]
#[ignore = "attaches a disk image; run by hand"]
fn full_and_ejected_volumes() {
    let hdiutil = |args: &[&str]| {
        assert!(std::process::Command::new("/usr/bin/hdiutil")
            .args(args)
            .status()
            .unwrap()
            .success());
    };
    let f = Fixture::new();
    let image = f.dir.path().join("small.dmg");
    let mount = f.dir.path().join("volume");
    let (image, mount_text) = (image.to_str().unwrap(), mount.to_str().unwrap());
    hdiutil(&[
        "create",
        "-quiet",
        "-size",
        "8m",
        "-fs",
        "HFS+",
        "-volname",
        "MdStoreTest",
        image,
    ]);
    fs::create_dir(&mount).unwrap();
    hdiutil(&[
        "attach",
        "-quiet",
        "-nobrowse",
        "-mountpoint",
        mount_text,
        image,
    ]);
    f.store.set_audio_dir(Some(&mount)).unwrap();
    let (m, tracks) = f.meeting(1);
    let mut w = f.store.block_writer(&m.id, &tracks[0].id).unwrap();
    let mut saved = 0;
    let error = loop {
        let samples = vec![1i16; 400_000].into();
        match w.write(PcmBlock {
            samples,
            ..pcm_block(0, saved)
        }) {
            Ok(()) => saved += 1,
            Err(e) => break e.code,
        }
    };
    drop(w);
    let kept = f.store.recover_audio(&m.id).unwrap();
    hdiutil(&["detach", "-quiet", "-force", mount_text]);
    let gone = (
        f.store.storage_available(),
        code(f.store.read_block(&m.id, 0, 0)),
    );
    assert_eq!(error, ErrorCode::DiskFull);
    assert_eq!((u64::from(kept.blocks), kept.problems.len()), (saved, 0));
    assert_eq!(gone, (false, ErrorCode::StorageUnavailable));
}

#[test]
fn microphones_added_during_a_recording_get_their_own_tracks() {
    let f = Fixture::new();
    let (m, tracks) = f.meeting(1);
    write_blocks(&f.store, &m.id, &tracks[0], 2);
    let added = f.store.add_tracks(&m.id, &new_tracks(2)).unwrap();
    assert_eq!(added.iter().map(|t| t.index).collect::<Vec<_>>(), [1, 2]);
    for t in &added {
        write_blocks(&f.store, &m.id, t, 2);
    }
    assert!(f.store.add_tracks(&m.id, &new_tracks(62)).is_err());
    f.store.finish_audio(&m.id).unwrap();
    assert_eq!(
        code(f.store.add_tracks(&m.id, &new_tracks(1))),
        ErrorCode::InvalidState
    );
    let f = f.reopen();
    assert_eq!(f.store.tracks(&m.id).unwrap().len(), 3);
    for track in 0..3 {
        for seq in 0..2 {
            assert_eq!(
                *f.store.read_block(&m.id, track, seq).unwrap(),
                pcm(track, seq)
            );
        }
    }
}

#[test]
fn a_meeting_language_can_change() {
    let f = Fixture::new();
    let (m, _) = f.meeting(1);
    for language in [Some("ta"), None, Some("en")] {
        f.store.set_meeting_language(&m.id, language).unwrap();
        assert_eq!(
            f.store.meeting(&m.id).unwrap().language.as_deref(),
            language
        );
    }
    assert_eq!(
        code(f.store.set_meeting_language("missing", None)),
        ErrorCode::NotFound
    );
}

#[test]
fn an_import_that_starts_over_still_knows_its_file() {
    let f = Fixture::new();
    let (m, _) = f.meeting(1);
    let job = f.store.enqueue(&m.id).unwrap();
    f.store
        .save_checkpoint(&job.id, "import", "source", b"file")
        .unwrap();
    f.store
        .save_checkpoint(&job.id, "speech", "0", b"words")
        .unwrap();
    f.store
        .reset_audio(&m.id, RecoveryPolicy::Recoverable, &new_tracks(1))
        .unwrap();
    let kept = |stage, key| f.store.checkpoint(&job.id, stage, key).unwrap();
    assert!(kept("import", "source").is_some());
    assert!(kept("speech", "0").is_none());
}
