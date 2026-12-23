use super::{record, Writers};
use crate::db::name_of;
use crate::error::{state, R};
use crate::store::lock;
use crate::Store;
use md_types::{AudioState, Result};
use rusqlite::Connection;

const CLEAR_CHECKPOINTS: &str = "DELETE FROM processing_checkpoints
    WHERE job_id IN (SELECT id FROM processing_jobs WHERE meeting_id = ?1)";

fn leftovers(db: &Connection, meeting_id: &str) -> R<i64> {
    Ok(db.query_row(
        "SELECT count(*) FROM processing_checkpoints
         WHERE job_id IN (SELECT id FROM processing_jobs WHERE meeting_id = ?1)",
        [meeting_id],
        |r| r.get(0),
    )?)
}

/// Enough to notice a transcript that changed or no longer opens, without
/// keeping a copy. Reading every row makes SQLCipher authenticate its pages.
fn fingerprint(db: &Connection, meeting_id: &str) -> R<(i64, i64)> {
    Ok(db.query_row(
        "SELECT count(*), coalesce(sum(length(text)), 0) FROM transcript_segments WHERE meeting_id = ?1",
        [meeting_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?)
}

impl Store {
    /// Destroys the audio key, then removes the files, then checks both and
    /// that the transcript still opens. On error the state is
    /// `DisposalFailed`, the key is already gone, and calling again resumes.
    pub fn dispose_audio(&self, meeting_id: &str) -> Result<()> {
        let mut writers = lock(&self.0.writers);
        let before = self
            .0
            .read(|db| Ok((record(db, meeting_id)?.state, fingerprint(db, meeting_id)?)))?;
        if before.0 == AudioState::Disposed {
            return Ok(());
        }
        let root = self.destroy_key(&mut writers, meeting_id)?;
        let result = self
            .remove_audio_files(root.as_deref(), meeting_id)
            .and_then(|()| self.0.truncate_wal())
            .and_then(|()| self.verify_disposed(meeting_id, before.1));
        self.0.write(|tx| {
            let kind = if result.is_ok() {
                tx.execute(
                    "DELETE FROM audio_chunks WHERE meeting_id = ?1",
                    [meeting_id],
                )?;
                tx.execute(
                    "UPDATE meetings SET audio_state = ?2 WHERE id = ?1",
                    (meeting_id, name_of(&AudioState::Disposed)),
                )?;
                "audio_disposed"
            } else {
                "audio_disposal_failed"
            };
            crate::maintenance::record(tx, kind, Some(meeting_id), "")
        })?;
        result
    }

    /// Meetings without a transcript whose only audio key is in memory. They
    /// are lost when the process ends.
    pub fn lost_on_exit(&self) -> Result<usize> {
        let ids: Vec<String> = lock(&self.0.memory_keys).keys().cloned().collect();
        let mut lost = 0;
        for id in ids {
            lost += usize::from(self.meeting(&id)?.speech_model.is_none());
        }
        Ok(lost)
    }

    /// Pieces of unfinished work kept for this meeting.
    pub fn checkpoint_count(&self, meeting_id: &str) -> Result<i64> {
        self.0.read(|db| leftovers(db, meeting_id))
    }

    /// Deletes every copy of a meeting's audio key and returns where its files
    /// are. Until the caller finishes, the state says that disposal failed, so
    /// a crash here is never mistaken for success.
    pub(crate) fn destroy_key(
        &self,
        writers: &mut Writers,
        meeting_id: &str,
    ) -> Result<Option<String>> {
        let root = self.0.write(|tx| {
            let root = record(tx, meeting_id)?.root;
            tx.execute("DELETE FROM audio_keys WHERE meeting_id = ?1", [meeting_id])?;
            // Unfinished work holds text and voice fingerprints, and is of no
            // use without the audio.
            tx.execute(CLEAR_CHECKPOINTS, [meeting_id])?;
            tx.execute(
                "UPDATE meetings SET audio_state = ?2 WHERE id = ?1",
                (meeting_id, name_of(&AudioState::DisposalFailed)),
            )?;
            Ok(root)
        })?;
        writers.revoke(meeting_id);
        lock(&self.0.memory_keys).remove(meeting_id);
        Ok(root)
    }

    fn verify_disposed(&self, meeting_id: &str, transcript: (i64, i64)) -> Result<()> {
        let db = self.0.fresh_connection()?;
        let key_gone = record(&db, meeting_id)?.wrapped_key.is_none()
            && !lock(&self.0.memory_keys).contains_key(meeting_id);
        if !key_gone {
            return Err(state("The audio key could not be destroyed."));
        }
        if leftovers(&db, meeting_id)? > 0 {
            return Err(state(
                "Unfinished work on this meeting could not be deleted.",
            ));
        }
        if fingerprint(&db, meeting_id)? != transcript {
            return Err(state(
                "The transcript could not be checked after deleting the audio.",
            ));
        }
        Ok(())
    }
}
