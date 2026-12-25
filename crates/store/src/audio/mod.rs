//! Encrypted audio blocks and the keys that open them.

mod dispose;
mod location;
mod part;
mod read;
mod recover;
mod write;

pub(crate) use location::default_root;
pub(crate) use part::{first_unwritten, written_parts};
pub use part::{Addition, NewPart};
pub use read::BlockInfo;
pub use recover::RecoveredAudio;
pub(crate) use write::Writers;

use crate::block::{self, Header, Position};
use crate::crypto::{failed, Key};
use crate::db::named;
use crate::error::{disposed, invalid, key_lost, not_found, storage_unavailable, R};
use crate::meetings::{check_tracks, insert_audio, load_tracks};
use crate::store::lock;
use crate::{db::name_of, error, os, NewTrack, Store};
use md_types::{AudioState, RecoveryPolicy, Result, Track};
use rusqlite::{Connection, OptionalExtension};
use uuid::Uuid;

/// What is needed to find and open a meeting's audio.
struct AudioRecord {
    state: AudioState,
    recovery: RecoveryPolicy,
    root: Option<String>,
    wrapped_key: Option<Vec<u8>>,
}

fn record(db: &Connection, meeting_id: &str) -> R<AudioRecord> {
    Ok(db
        .prepare_cached(
            "SELECT m.audio_state, m.recovery, m.audio_root, k.wrapped
             FROM meetings m LEFT JOIN audio_keys k ON k.meeting_id = m.id WHERE m.id = ?1",
        )?
        .query_row([meeting_id], |r| {
            Ok(AudioRecord {
                state: named(r, 0)?,
                recovery: named(r, 1)?,
                root: r.get(2)?,
                wrapped_key: r.get(3)?,
            })
        })?)
}

/// The file name format and nonces use the raw id.
fn meeting_uuid(meeting_id: &str) -> Result<Uuid> {
    Uuid::parse_str(meeting_id).map_err(|_| not_found())
}

impl Store {
    /// Seals and opens random samples in memory with the meeting's key, to
    /// find a key problem before there is audio to lose.
    pub fn check_encryption(&self, meeting_id: &str) -> Result<()> {
        let key = self.audio_key(meeting_id)?;
        let mut samples = Vec::with_capacity(1600);
        while samples.len() < 1600 {
            let random = Key::generate()?;
            samples.extend(
                random
                    .bytes()
                    .as_chunks()
                    .0
                    .iter()
                    .map(|b| i16::from_le_bytes(*b)),
            );
        }
        // No real track or block can reach these numbers, so the nonce is
        // never one that protects audio.
        let at = Position {
            meeting: meeting_uuid(meeting_id)?,
            track: u32::MAX,
            seq: u64::MAX,
        };
        let samples_len = samples.len() as u32;
        let header = Header {
            at,
            start_us: 0,
            end_us: 0,
            samples: samples_len,
            gap_before: false,
        };
        let sealed = block::seal(&key, &header, &samples)?;
        match block::open(&key, at, sealed) {
            Ok((_, opened)) if *opened == samples => Ok(()),
            _ => Err(failed(
                "The encryption check failed, so nothing was recorded.",
            )),
        }
    }

    /// Starts an unfinished import over. The old key, files, tracks and block
    /// rows are destroyed and a new key is made: block numbers restart, and a
    /// nonce must never repeat under one key. The transcript is untouched.
    pub fn reset_audio(
        &self,
        meeting_id: &str,
        policy: RecoveryPolicy,
        tracks: &[NewTrack],
    ) -> Result<Vec<Track>> {
        check_tracks(tracks)?;
        let mut writers = lock(&self.0.writers);
        let old_root = self.destroy_key(&mut writers, meeting_id, true)?;
        self.remove_audio_files(old_root.as_deref(), meeting_id)?;

        let key = Key::generate()?;
        let wrapped = self.wrap_key(&key, policy, meeting_id)?;
        let root = self.custom_root();
        let dir = self.audio_root(root.as_deref()).join(meeting_id);
        os::private_dir(&dir).map_err(|e| error::io(&e))?;
        let tracks = self.0.write(|tx| {
            tx.execute("DELETE FROM audio_chunks WHERE meeting_id = ?1", [meeting_id])?;
            tx.execute("DELETE FROM meeting_tracks WHERE meeting_id = ?1", [meeting_id])?;
            insert_audio(tx, meeting_id, wrapped.as_deref(), tracks)?;
            tx.execute(
                "UPDATE meetings SET audio_state = ?2, recovery = ?3, audio_root = ?4, duration_ms = 0
                 WHERE id = ?1",
                (meeting_id, name_of(&AudioState::Available), name_of(&policy), root),
            )?;
            load_tracks(tx, meeting_id)
        })?;
        self.keep_memory_key(meeting_id, key, policy);
        Ok(tracks)
    }

    /// Whether the audio can still be read. An error if it can, but its drive
    /// is not connected.
    pub fn audio_available(&self, meeting_id: &str) -> Result<bool> {
        let record = self.0.read(|db| record(db, meeting_id))?;
        let has_key = match record.recovery {
            RecoveryPolicy::Recoverable => record.wrapped_key.is_some(),
            RecoveryPolicy::MemoryOnly => lock(&self.0.memory_keys).contains_key(meeting_id),
        };
        if record.state != AudioState::Available || !has_key {
            return Ok(false);
        }
        let root = self.audio_root(record.root.as_deref());
        if !root.is_dir() {
            return Err(storage_unavailable());
        }
        Ok(root.join(meeting_id).is_dir())
    }

    /// Records how many blocks each track has. Nothing more can be written,
    /// and reads fail if the count ever differs.
    pub fn finish_audio(&self, meeting_id: &str) -> Result<()> {
        self.0.write(|tx| {
            record(tx, meeting_id)?;
            tx.execute(
                "UPDATE meeting_tracks SET expected_blocks =
                     (SELECT count(*) FROM audio_chunks c
                      WHERE c.meeting_id = meeting_tracks.meeting_id
                        AND c.track_index = meeting_tracks.track_index)
                 WHERE meeting_id = ?1 AND expected_blocks IS NULL",
                [meeting_id],
            )?;
            Ok(())
        })
    }

    fn audio_key(&self, meeting_id: &str) -> Result<Key> {
        let record = self.0.read(|db| record(db, meeting_id))?;
        self.key_of(&record, meeting_id)
    }

    fn key_of(&self, record: &AudioRecord, meeting_id: &str) -> Result<Key> {
        match record.state {
            AudioState::Available => {}
            AudioState::KeyLost => return Err(key_lost()),
            AudioState::Disposed | AudioState::DisposalFailed => return Err(disposed()),
        }
        match record.recovery {
            RecoveryPolicy::MemoryOnly => lock(&self.0.memory_keys)
                .get(meeting_id)
                .cloned()
                .ok_or_else(key_lost),
            RecoveryPolicy::Recoverable => {
                let wrapped = record
                    .wrapped_key
                    .as_deref()
                    .ok_or_else(|| failed("The key for this meeting's audio is missing."))?;
                self.0.wrapping_key(false)?.unwrap(wrapped, meeting_id)
            }
        }
    }

    /// The key as it may be stored, or None when policy forbids storing it.
    pub(crate) fn wrap_key(
        &self,
        key: &Key,
        policy: RecoveryPolicy,
        meeting_id: &str,
    ) -> Result<Option<Vec<u8>>> {
        if policy == RecoveryPolicy::MemoryOnly {
            return Ok(None);
        }
        let sql = "SELECT EXISTS (SELECT 1 FROM audio_keys)";
        let in_use: bool = self.0.read(|db| Ok(db.query_row(sql, [], |r| r.get(0))?))?;
        self.0
            .wrapping_key(!in_use)?
            .wrap(key, meeting_id)
            .map(Some)
    }

    pub(crate) fn keep_memory_key(&self, meeting_id: &str, key: Key, policy: RecoveryPolicy) {
        if policy == RecoveryPolicy::MemoryOnly {
            lock(&self.0.memory_keys).insert(meeting_id.into(), key);
        }
    }

    /// At start no memory-only key can still exist.
    pub(crate) fn mark_lost_keys(&self) -> Result<()> {
        self.0.write(|tx| {
            let lost = tx.execute(
                "UPDATE meetings SET audio_state = ?1 WHERE audio_state = ?2 AND recovery = ?3",
                (
                    name_of(&AudioState::KeyLost),
                    name_of(&AudioState::Available),
                    name_of(&RecoveryPolicy::MemoryOnly),
                ),
            )?;
            if lost > 0 {
                crate::maintenance::record(
                    tx,
                    "audio_keys_lost",
                    None,
                    &format!("meetings={lost}"),
                )?;
            }
            Ok(())
        })
    }

    /// How many blocks a finished track has, if it is finished. None for a
    /// track whose audio went with an earlier key.
    fn require_track(
        db: &Connection,
        meeting_id: &str,
        track_index: u32,
    ) -> R<Option<Option<u64>>> {
        db.prepare_cached(
            "SELECT expected_blocks, erased FROM meeting_tracks
             WHERE meeting_id = ?1 AND track_index = ?2",
        )?
        .query_row((meeting_id, track_index), |r| {
            let erased: bool = r.get(1)?;
            Ok(if erased { None } else { Some(r.get(0)?) })
        })
        .optional()?
        .ok_or_else(|| invalid("That track does not exist.").into())
    }
}
