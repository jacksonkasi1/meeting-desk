use crate::error::{invalid, io, storage_unavailable, StoreError, R};
use crate::store::now_ms;
use crate::{os, Store};
use md_types::{Result, StoredAudio, StoredTrash};
use rusqlite::Connection;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sizes {
    /// Encrypted audio of every meeting, wherever it is stored.
    pub audio: u64,
    /// The database with its write-ahead log.
    pub database: u64,
}

/// What meetings take, for the storage page. The rest of its figures come from
/// elsewhere.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Holdings {
    pub audio: StoredAudio,
    pub trash: StoredTrash,
    /// Outside the Trash, and not being recorded.
    pub meetings: u32,
    pub quick_notes: u32,
}

/// Meetings outside the Trash with a recording and a transcript of it. Their
/// words are safe without the audio.
const TRANSCRIBED: &str = "m.trashed_at_ms IS NULL
    AND EXISTS (SELECT 1 FROM audio_chunks c WHERE c.meeting_id = m.id)
    AND EXISTS (SELECT 1 FROM transcript_segments s WHERE s.meeting_id = m.id)";
/// Nothing records or reads their audio, or still will. A part whose words
/// are not written yet has no other record than its audio.
const AT_REST: &str = "m.status <> 'recording' AND NOT EXISTS
    (SELECT 1 FROM processing_jobs j WHERE j.meeting_id = m.id
     AND j.state NOT IN ('completed', 'failed', 'cancelled'))
    AND NOT EXISTS (SELECT 1 FROM unwritten_parts u WHERE u.meeting_id = m.id)";

/// Rewriting the database holds a copy of it in memory, so a larger one is
/// left as it is.
const MOST_TO_COMPACT: u64 = 256 << 20;
/// Less than this is not worth the wait, and is soon used again.
const LEAST_TO_FREE: u64 = 1 << 20;

pub(crate) fn record(db: &Connection, kind: &str, meeting_id: Option<&str>, detail: &str) -> R<()> {
    db.execute(
        "INSERT INTO audit_events (at_ms, kind, meeting_id, detail) VALUES (?1, ?2, ?3, ?4)",
        (now_ms(), kind, meeting_id, detail),
    )?;
    Ok(())
}

impl Store {
    /// Records that something happened. `detail` must never hold titles,
    /// names, transcript text or paths.
    pub fn audit(&self, kind: &str, meeting_id: Option<&str>, detail: &str) -> Result<()> {
        if kind.is_empty() || kind.len() > 64 || detail.len() > 4096 {
            return Err(invalid("An audit entry is too long."));
        }
        self.0.write(|tx| record(tx, kind, meeting_id, detail))
    }

    pub fn sizes(&self) -> Result<Sizes> {
        let sql = "SELECT coalesce(sum(bytes), 0) FROM audio_chunks";
        let audio = self.0.read(|db| Ok(db.query_row(sql, [], |r| r.get(0))?))?;
        let database = ["", "-wal", "-shm"]
            .iter()
            .filter_map(|suffix| {
                let mut name = self.0.database_path().into_os_string();
                name.push(suffix);
                std::fs::metadata(name).ok()
            })
            .map(|m| m.len())
            .sum();
        Ok(Sizes { audio, database })
    }

    /// Free space where new audio will be written.
    pub fn free_bytes(&self) -> Result<u64> {
        os::free_bytes(&self.audio_dir()).map_err(|_| storage_unavailable())
    }

    /// Free and total bytes there.
    pub fn disk_space(&self) -> Result<(u64, u64)> {
        os::disk_space(&self.audio_dir()).map_err(|_| storage_unavailable())
    }

    pub fn holdings(&self) -> Result<Holdings> {
        self.0.read(|db| {
            let number = |sql: &str| db.query_row(sql, [], |r| r.get::<_, u32>(0));
            // Every block is read once, for the Trash and the rest together.
            let mut audio = db.prepare(
                "SELECT m.trashed_at_ms IS NOT NULL, sum(a.bytes), count(*)
                 FROM (SELECT meeting_id, sum(bytes) AS bytes FROM audio_chunks
                       GROUP BY meeting_id) a
                 JOIN meetings m ON m.id = a.meeting_id GROUP BY 1",
            )?;
            let mut rows = audio.query([])?;
            let (mut bytes, mut recordings, mut trashed_bytes) = (0u64, 0u32, 0u64);
            while let Some(row) = rows.next()? {
                if row.get(0)? {
                    trashed_bytes = row.get(1)?;
                } else {
                    (bytes, recordings) = (row.get(1)?, row.get(2)?);
                }
            }
            let meetings = number(&format!(
                "SELECT count(*) FROM meetings m WHERE {TRANSCRIBED} AND {AT_REST}"
            ))?;
            Ok(Holdings {
                audio: StoredAudio {
                    bytes,
                    meetings,
                    kept: recordings - meetings,
                },
                trash: StoredTrash {
                    bytes: trashed_bytes,
                    meetings: number(
                        "SELECT count(*) FROM meetings WHERE trashed_at_ms IS NOT NULL",
                    )?,
                },
                meetings: number(
                    "SELECT count(*) FROM meetings
                     WHERE trashed_at_ms IS NULL AND status <> 'recording'",
                )?,
                quick_notes: number(
                    "SELECT count(*) FROM quick_notes WHERE deleted_at_ms IS NULL",
                )?,
            })
        })
    }

    /// Meetings whose recording a person can do without, those in use included.
    pub fn transcribed_with_audio(&self) -> Result<Vec<String>> {
        self.0.read(|db| {
            let sql = format!("SELECT m.id FROM meetings m WHERE {TRANSCRIBED}");
            let mut statement = db.prepare(&sql)?;
            let rows = statement.query_map([], |r| r.get(0))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
    }

    /// Whether the recording of this one can go at this moment.
    pub fn audio_can_go(&self, meeting_id: &str) -> Result<bool> {
        self.0.read(|db| {
            let sql = format!(
                "SELECT EXISTS (SELECT 1 FROM meetings m
                 WHERE m.id = ?1 AND {TRANSCRIBED} AND {AT_REST})"
            );
            Ok(db.query_row(&sql, [meeting_id], |r| r.get(0))?)
        })
    }

    /// Gives the space of what was deleted back to the disk. SQLite keeps it
    /// for later otherwise. Saving waits meanwhile, so never during a
    /// recording.
    pub fn compact(&self) -> Result<()> {
        let (pages, empty) = self.0.read(|db| {
            let value = |name: &str| db.query_row(name, [], |r| r.get::<_, u64>(0));
            Ok((value("PRAGMA page_count")?, value("PRAGMA freelist_count")?))
        })?;
        // SQLCipher does not give the size of a page as a number.
        let file = std::fs::metadata(self.0.database_path()).map_err(|e| io(&e))?;
        let size = file.len();
        let unused = size / pages.max(1) * empty;
        if unused < LEAST_TO_FREE || size.saturating_sub(unused) > MOST_TO_COMPACT {
            return Ok(());
        }
        self.0
            .fresh_connection()?
            .execute_batch("VACUUM")
            .map_err(StoreError::from)?;
        self.0.truncate_wal()
    }
}
