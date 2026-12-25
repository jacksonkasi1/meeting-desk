//! Recording a finished meeting further. The new part gets tracks of its own,
//! after those the meeting has, so that no block number of an earlier track is
//! ever used again.

use super::record;
use crate::crypto::Key;
use crate::db::{name_of, named};
use crate::error::{self, changed_since, invalid, state, R};
use crate::meetings::{self, insert_tracks, load_tracks, MAX_TRACKS};
use crate::{jobs, os, NewTrack, Store};
use md_types::{
    AudioState, JobState, Meeting, MeetingOrigin, MeetingStatus, RecoveryPolicy, Result, Track,
};
use rusqlite::{Connection, OptionalExtension};
use std::collections::BTreeSet;

/// The tracks of a part that is about to be recorded.
#[derive(Debug, Clone)]
pub struct NewPart {
    pub tracks: Vec<Track>,
    /// Where the part begins on the timeline of the meeting: at the end of
    /// what was recorded before. The time in between is not part of it.
    pub starts_at_ms: i64,
}

/// What a meeting holds that its transcript does not.
#[derive(Debug, Clone)]
pub struct Addition {
    /// Tracks recorded since the transcript was written, with audio.
    pub new: Vec<Track>,
    /// The tracks the transcript was written from, and whether their audio is
    /// still there.
    pub earlier: Vec<(Track, bool)>,
}

struct Unwritten {
    first_part: u32,
    status_before: MeetingStatus,
    duration_before_ms: i64,
}

fn unwritten(db: &Connection, meeting_id: &str) -> R<Option<Unwritten>> {
    Ok(db
        .prepare_cached(
            "SELECT first_part, status_before, duration_before_ms FROM unwritten_parts
             WHERE meeting_id = ?1",
        )?
        .query_row([meeting_id], |r| {
            Ok(Unwritten {
                first_part: r.get(0)?,
                status_before: named(r, 1)?,
                duration_before_ms: r.get(2)?,
            })
        })
        .optional()?)
}

/// The first part that is not in the transcript, if there is one.
pub(crate) fn first_unwritten(db: &Connection, meeting_id: &str) -> R<Option<u32>> {
    Ok(unwritten(db, meeting_id)?.map(|u| u.first_part))
}

/// How many parts the transcript holds.
pub(crate) fn written_parts(db: &Connection, meeting_id: &str) -> R<u32> {
    if let Some(first) = first_unwritten(db, meeting_id)? {
        return Ok(first);
    }
    Ok(db.query_row(
        "SELECT coalesce(max(part), 0) + 1 FROM meeting_tracks WHERE meeting_id = ?1",
        [meeting_id],
        |r| r.get(0),
    )?)
}

/// The numbers of the tracks of the part recorded last, less those whose
/// audio went with an earlier key.
pub(super) fn last_part(db: &Connection, meeting_id: &str) -> R<BTreeSet<u32>> {
    let mut statement = db.prepare_cached(
        "SELECT track_index FROM meeting_tracks WHERE meeting_id = ?1 AND erased = 0
         AND part = (SELECT max(part) FROM meeting_tracks WHERE meeting_id = ?1)",
    )?;
    let rows = statement.query_map([meeting_id], |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Only a meeting that was recorded here, is at rest and has been transcribed.
fn may_go_on(db: &Connection, meeting: &Meeting) -> R<()> {
    if meeting.origin == MeetingOrigin::Imported {
        return Err(invalid("A file that was added cannot be recorded further.")
            .with_action("Start a new recording instead.")
            .into());
    }
    let working = jobs::latest(db, &meeting.id)?.is_some_and(|j| {
        !matches!(
            j.state,
            JobState::Completed | JobState::Failed | JobState::Cancelled
        )
    });
    let refusal = match meeting.status {
        MeetingStatus::Recording => "This meeting is being recorded.",
        MeetingStatus::Queued | MeetingStatus::Processing => {
            "This meeting is being transcribed. Record more when that is done."
        }
        _ if working => "This meeting is being transcribed. Record more when that is done.",
        MeetingStatus::Ready | MeetingStatus::NeedsReview | MeetingStatus::Completed => {
            return Ok(())
        }
        _ => "This meeting has no transcript yet. Transcribe it before recording more.",
    };
    Err(state(refusal).into())
}

/// Where everything recorded and written so far ends.
fn end_ms(db: &Connection, meeting: &Meeting) -> R<i64> {
    Ok(db.query_row(
        "SELECT max(?2,
             coalesce((SELECT max(end_ms) FROM transcript_segments WHERE meeting_id = ?1), 0),
             (coalesce((SELECT max(end_us) FROM audio_chunks WHERE meeting_id = ?1), 0) + 999)
                 / 1000)",
        (&meeting.id, meeting.duration_ms),
        |r| r.get(0),
    )?)
}

impl Store {
    /// Whether a meeting could be recorded further at this moment.
    pub fn can_record_more(&self, meeting_id: &str) -> Result<()> {
        self.0
            .read(|db| may_go_on(db, &meetings::load(db, meeting_id)?))
    }

    /// Opens a further part of a finished meeting: new tracks after those it
    /// has, and the status of a recording. Everything else of the meeting
    /// stays as it is.
    ///
    /// The blocks of the new tracks are sealed with the meeting's key. Their
    /// track numbers were never used, so no nonce repeats under it. If the
    /// audio of the meeting is gone, what is left of it is destroyed first and
    /// the part gets a new key made as for a new meeting, kept by `policy`. A
    /// key that was destroyed is never made again, and the earlier tracks are
    /// marked as without audio.
    pub fn begin_part(
        &self,
        meeting_id: &str,
        policy: RecoveryPolicy,
        new: &[NewTrack],
    ) -> Result<NewPart> {
        if new.is_empty() {
            return Err(invalid("Choose a microphone to record with."));
        }
        self.can_record_more(meeting_id)?;
        let fresh = if self.audio_available(meeting_id)? {
            None
        } else {
            self.dispose_audio(meeting_id)?;
            let key = Key::generate()?;
            let wrapped = self.wrap_key(&key, policy, meeting_id)?;
            let root = self.custom_root();
            let dir = self.audio_root(root.as_deref()).join(meeting_id);
            os::private_dir(&dir).map_err(|e| error::io(&e))?;
            Some((key, wrapped, root, dir))
        };
        let started = self.0.write(|tx| {
            let meeting = meetings::load(tx, meeting_id)?;
            may_go_on(tx, &meeting)?;
            let audio = record(tx, meeting_id)?.state;
            match &fresh {
                Some(_) if audio != AudioState::Disposed => return Err(changed_since().into()),
                None if audio != AudioState::Available => return Err(changed_since().into()),
                None => {}
                Some((_, wrapped, root, _)) => {
                    tx.execute(
                        "UPDATE meeting_tracks SET erased = 1 WHERE meeting_id = ?1",
                        [meeting_id],
                    )?;
                    if let Some(wrapped) = wrapped {
                        tx.execute(
                            "INSERT INTO audio_keys (meeting_id, wrapped) VALUES (?1, ?2)",
                            (meeting_id, wrapped),
                        )?;
                    }
                    tx.execute(
                        "UPDATE meetings SET audio_state = ?2, recovery = ?3, audio_root = ?4
                         WHERE id = ?1",
                        (
                            meeting_id,
                            name_of(&AudioState::Available),
                            name_of(&policy),
                            root,
                        ),
                    )?;
                }
            }
            let existing = load_tracks(tx, meeting_id)?.len();
            if existing + new.len() > MAX_TRACKS {
                return Err(invalid("This meeting was recorded further too many times.")
                    .with_action("Start a new recording instead.")
                    .into());
            }
            let part: u32 = tx.query_row(
                "SELECT coalesce(max(part) + 1, 0) FROM meeting_tracks WHERE meeting_id = ?1",
                [meeting_id],
                |r| r.get(0),
            )?;
            insert_tracks(tx, meeting_id, existing, part, new)?;
            let starts_at_ms = end_ms(tx, &meeting)?;
            // One that is waiting for its words already keeps what it noted.
            tx.execute(
                "INSERT OR IGNORE INTO unwritten_parts
                     (meeting_id, first_part, status_before, duration_before_ms)
                 VALUES (?1, ?2, ?3, ?4)",
                (
                    meeting_id,
                    part,
                    name_of(&meeting.status),
                    meeting.duration_ms,
                ),
            )?;
            tx.execute(
                "UPDATE meetings SET status = ?2 WHERE id = ?1",
                (meeting_id, name_of(&MeetingStatus::Recording)),
            )?;
            let detail = format!("part={part} new_key={}", fresh.is_some());
            crate::maintenance::record(tx, "recording_resumed", Some(meeting_id), &detail)?;
            Ok(NewPart {
                tracks: load_tracks(tx, meeting_id)?.split_off(existing),
                starts_at_ms,
            })
        });
        if let Some((key, _, _, dir)) = fresh {
            match started {
                Ok(_) => self.keep_memory_key(meeting_id, key, policy),
                Err(_) => drop(std::fs::remove_dir(dir)),
            }
        }
        started
    }

    /// Ends a part that has nothing to write: nothing was recorded, or what
    /// was recorded cannot be opened. Tracks that never held a block are taken
    /// away again, which is safe because nothing was sealed with their number.
    /// Returns whether the meeting is as it was before the part. It is not
    /// when an earlier part still waits for its words; then only the status
    /// goes back.
    pub fn drop_part(&self, meeting_id: &str) -> Result<bool> {
        self.finish_audio(meeting_id)?;
        let dropped = self.0.write(|tx| {
            let Some(part) = unwritten(tx, meeting_id)? else {
                return Ok(None);
            };
            let mut statement = tx.prepare(
                "SELECT id, part >= ?2 AND writer_used = 0 FROM meeting_tracks
                 WHERE meeting_id = ?1 ORDER BY track_index DESC",
            )?;
            let tracks = statement
                .query_map((meeting_id, part.first_part), |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, bool>(1)?))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            // Only from the end, so that the numbers stay without holes.
            for (id, _) in tracks.iter().take_while(|t| t.1) {
                tx.execute("DELETE FROM meeting_tracks WHERE id = ?1", [id])?;
            }
            let status = name_of(&part.status_before);
            let waiting: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM meeting_tracks t JOIN meetings m ON m.id = t.meeting_id
                     WHERE t.meeting_id = ?1 AND t.part >= ?2 AND t.erased = 0
                       AND t.writer_used = 1 AND m.audio_state = ?3)",
                (meeting_id, part.first_part, name_of(&AudioState::Available)),
                |r| r.get(0),
            )?;
            if waiting {
                tx.execute(
                    "UPDATE meetings SET status = ?2 WHERE id = ?1",
                    (meeting_id, status),
                )?;
                return Ok(Some((false, false)));
            }
            tx.execute(
                "DELETE FROM unwritten_parts WHERE meeting_id = ?1",
                [meeting_id],
            )?;
            tx.execute(
                "UPDATE meetings SET status = ?2, duration_ms = ?3 WHERE id = ?1",
                (meeting_id, status, part.duration_before_ms),
            )?;
            // A key made for this part alone has sealed nothing.
            let unused: bool = tx.query_row(
                "SELECT audio_state = ?2 AND NOT EXISTS
                     (SELECT 1 FROM audio_chunks WHERE meeting_id = ?1)
                 FROM meetings WHERE id = ?1",
                (meeting_id, name_of(&AudioState::Available)),
                |r| r.get(0),
            )?;
            crate::maintenance::record(tx, "recording_not_resumed", Some(meeting_id), "")?;
            Ok(Some((true, unused)))
        })?;
        match dropped {
            None => Ok(false),
            Some((as_before, unused)) => {
                if unused {
                    self.dispose_audio(meeting_id)?;
                }
                Ok(as_before)
            }
        }
    }

    /// Whether a part of the meeting waits for its words.
    pub fn has_unwritten_part(&self, meeting_id: &str) -> Result<bool> {
        self.0
            .read(|db| Ok(first_unwritten(db, meeting_id)?.is_some()))
    }

    /// What was recorded since the transcript was written. None for a meeting
    /// whose transcript holds all of it.
    pub fn unwritten_part(&self, meeting_id: &str) -> Result<Option<Addition>> {
        self.0.read(|db| {
            meetings::load(db, meeting_id)?;
            let Some(first) = first_unwritten(db, meeting_id)? else {
                return Ok(None);
            };
            let mut statement = db.prepare_cached(
                "SELECT track_index, part, erased FROM meeting_tracks
                 WHERE meeting_id = ?1 ORDER BY track_index",
            )?;
            let kinds = statement
                .query_map([meeting_id], |r| {
                    Ok((
                        r.get::<_, u32>(0)?,
                        r.get::<_, u32>(1)?,
                        r.get::<_, bool>(2)?,
                    ))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let mut addition = Addition {
                new: vec![],
                earlier: vec![],
            };
            for (track, (_, part, erased)) in load_tracks(db, meeting_id)?.into_iter().zip(kinds) {
                if part < first {
                    addition.earlier.push((track, !erased));
                } else if !erased {
                    addition.new.push(track);
                }
            }
            Ok(Some(addition))
        })
    }

    /// Whether the audio of every part is still there, as far as its key goes.
    /// False after a part was recorded with a new key.
    pub fn audio_is_whole(&self, meeting_id: &str) -> Result<bool> {
        let sql = "SELECT NOT EXISTS (SELECT 1 FROM meeting_tracks
                   WHERE meeting_id = ?1 AND erased = 1)";
        self.0
            .read(|db| Ok(db.query_row(sql, [meeting_id], |r| r.get(0))?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MemorySecretStore, NewMeeting};
    use md_types::{PcmBlock, UsedModels};
    use std::sync::Arc;
    use zeroize::Zeroizing;

    fn track() -> NewTrack {
        NewTrack {
            label: "Mic".into(),
            participant: None,
        }
    }

    fn block() -> PcmBlock {
        PcmBlock {
            start_us: 0,
            end_us: 100_000,
            gap_before: false,
            samples: Zeroizing::new(vec![7; 1600]),
        }
    }

    /// The key itself cannot be seen from outside, so this is tested here.
    #[test]
    fn a_part_keeps_the_key_while_the_audio_is_there_and_never_gets_an_old_one() {
        let dir = tempfile::tempdir().unwrap();
        let secrets = Arc::new(MemorySecretStore::new());
        let store = Store::open(&dir.path().join("data"), secrets).unwrap();
        let new = NewMeeting {
            title: "Board".into(),
            origin: MeetingOrigin::Recorded,
            source_name: None,
            language: None,
            expected_speakers: None,
        };
        let policy = RecoveryPolicy::Recoverable;
        let (meeting, tracks) = store.create_meeting(new, policy, &[track()]).unwrap();
        let id = &meeting.id;
        let mut writer = store.block_writer(id, &tracks[0].id).unwrap();
        writer.write(block()).unwrap();
        drop(writer);
        store.finish_audio(id).unwrap();
        store
            .replace_transcript(id, &[], &[], &UsedModels::default())
            .unwrap();
        let rest = |store: &Store| {
            store
                .0
                .write(|tx| Ok(tx.execute("DELETE FROM unwritten_parts", [])?))
                .unwrap();
            store.finish_audio(id).unwrap();
            store.set_meeting_status(id, MeetingStatus::Ready).unwrap();
        };
        rest(&store);
        let first = *store.audio_key(id).unwrap().bytes();

        let part = store.begin_part(id, policy, &[track()]).unwrap();
        assert_eq!(*store.audio_key(id).unwrap().bytes(), first);
        let mut writer = store.block_writer(id, &part.tracks[0].id).unwrap();
        writer.write(block()).unwrap();
        drop(writer);
        rest(&store);

        let mut keys = vec![first];
        for _ in 0..3 {
            store.dispose_audio(id).unwrap();
            assert!(store.audio_key(id).is_err());
            store.begin_part(id, policy, &[track()]).unwrap();
            let key = *store.audio_key(id).unwrap().bytes();
            assert!(!keys.contains(&key), "a key that was destroyed came back");
            keys.push(key);
            rest(&store);
        }
        // Every block ever sealed had a place of its own under its key.
        let places: Vec<(u32, bool)> = store
            .0
            .read(|db| {
                let mut statement =
                    db.prepare("SELECT track_index, erased FROM meeting_tracks ORDER BY 1")?;
                let rows = statement.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
                Ok(rows.collect::<rusqlite::Result<_>>()?)
            })
            .unwrap();
        assert_eq!(
            places,
            [(0, true), (1, true), (2, true), (3, true), (4, false)]
        );
    }
}
