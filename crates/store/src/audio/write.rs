use super::{meeting_uuid, record};
use crate::block::{self, Header, Position, MAX_SAMPLES};
use crate::crypto::Key;
use crate::error::{self, disposed, invalid, not_found, state};
use crate::store::{lock, Inner};
use crate::{os, Store};
use md_types::{BlockWriter, PcmBlock, Result};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, Weak};

/// A writer's key. Taking it out stops the writer; holding the lock waits for
/// a block that is being written.
type WriterKey = Mutex<Option<Key>>;

/// Live writers by meeting, so that destroying a key reaches their copies.
#[derive(Default)]
pub(crate) struct Writers(HashMap<String, Vec<Weak<WriterKey>>>);

impl Writers {
    fn add(&mut self, meeting_id: &str, key: &Arc<WriterKey>) {
        self.0.retain(|_, keys| {
            keys.retain(|k| k.strong_count() > 0);
            !keys.is_empty()
        });
        self.0
            .entry(meeting_id.into())
            .or_default()
            .push(Arc::downgrade(key));
    }

    pub fn revoke(&mut self, meeting_id: &str) {
        for key in self
            .0
            .remove(meeting_id)
            .iter()
            .flatten()
            .filter_map(Weak::upgrade)
        {
            lock(&key).take();
        }
    }

    pub fn any(&self, meeting_id: &str) -> bool {
        self.0
            .get(meeting_id)
            .is_some_and(|keys| keys.iter().any(|k| k.strong_count() > 0))
    }
}

struct Writer {
    store: Arc<Inner>,
    key: Arc<WriterKey>,
    meeting_id: String,
    track_id: String,
    dir: PathBuf,
    next: Position,
    /// Audio went missing before a block that had no samples.
    pending_gap: bool,
    /// Set for the duration of every write and left set by a failure. A block
    /// number is used for one attempt only, so its nonce cannot repeat.
    stopped: bool,
}

impl Store {
    /// The only writer a track will ever accept blocks from.
    pub fn block_writer(&self, meeting_id: &str, track_id: &str) -> Result<Box<dyn BlockWriter>> {
        // Held so that disposal cannot run between reading the key and
        // registering the writer.
        let mut writers = lock(&self.0.writers);
        let (record, track, usable) = self.0.read(|db| {
            let (track, usable) = db.query_row(
                "SELECT track_index, writer_used = 0 AND expected_blocks IS NULL
                 FROM meeting_tracks WHERE id = ?1 AND meeting_id = ?2",
                (track_id, meeting_id),
                |r| Ok((r.get(0)?, r.get::<_, bool>(1)?)),
            )?;
            Ok((record(db, meeting_id)?, track, usable))
        })?;
        if !usable {
            return Err(already_written());
        }
        let key = Arc::new(Mutex::new(Some(self.key_of(&record, meeting_id)?)));
        writers.add(meeting_id, &key);
        Ok(Box::new(Writer {
            store: self.0.clone(),
            key,
            meeting_id: meeting_id.into(),
            track_id: track_id.into(),
            dir: self.audio_root(record.root.as_deref()).join(meeting_id),
            next: Position {
                meeting: meeting_uuid(meeting_id)?,
                track,
                seq: 0,
            },
            pending_gap: false,
            stopped: false,
        }))
    }
}

fn already_written() -> md_types::AppError {
    state("This track already has audio.")
}

impl BlockWriter for Writer {
    fn write(&mut self, block: PcmBlock) -> Result<()> {
        if block.samples.len() > MAX_SAMPLES || block.start_us < 0 || block.end_us < block.start_us
        {
            return Err(invalid("An audio block has an unusable size or time."));
        }
        if block.samples.is_empty() {
            self.pending_gap |= block.gap_before;
            return Ok(());
        }
        if std::mem::replace(&mut self.stopped, true) {
            return Err(state(
                "Recording stopped because an earlier block could not be saved.",
            ));
        }
        let key = self.key.clone();
        let key = lock(&key);
        self.store_block(key.as_ref().ok_or_else(disposed)?, &block)?;
        self.next.seq += 1;
        self.pending_gap = false;
        self.stopped = false;
        Ok(())
    }
}

impl Writer {
    fn store_block(&self, key: &Key, block: &PcmBlock) -> Result<()> {
        let Position { track, seq, .. } = self.next;
        self.claim_track()?;
        let header = Header {
            at: self.next,
            start_us: block.start_us,
            end_us: block.end_us,
            samples: block.samples.len() as u32,
            gap_before: block.gap_before || self.pending_gap,
        };
        let file = block::seal(key, &header, &block.samples)?;
        os::write_new(&self.dir, &block::file_name(track, seq), &file)
            .map_err(|e| error::io(&e))?;
        // From here a crash is repaired by `recover_audio`.
        self.store
            .write(|tx| super::recover::insert_row(tx, &self.meeting_id, &header))
    }

    /// Fails once the recording is finished, and for a second writer.
    fn claim_track(&self) -> Result<()> {
        let first = self.next.seq == 0;
        let ready = self.store.write(|tx| {
            if first {
                let claimed = tx
                    .prepare_cached(
                        "UPDATE meeting_tracks SET writer_used = 1
                         WHERE id = ?1 AND writer_used = 0 AND expected_blocks IS NULL",
                    )?
                    .execute([&self.track_id])?;
                return Ok(claimed == 1);
            }
            tx.prepare_cached("SELECT expected_blocks IS NULL FROM meeting_tracks WHERE id = ?1")?
                .query_row([&self.track_id], |r| r.get(0))
                .map_err(|_| not_found().into())
        })?;
        if ready {
            Ok(())
        } else {
            Err(already_written())
        }
    }
}
