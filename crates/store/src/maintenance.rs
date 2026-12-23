use crate::error::{invalid, storage_unavailable, R};
use crate::store::now_ms;
use crate::{os, Store};
use md_types::Result;
use rusqlite::Connection;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sizes {
    /// Encrypted audio of every meeting, wherever it is stored.
    pub audio: u64,
    /// The database with its write-ahead log.
    pub database: u64,
}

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
}
