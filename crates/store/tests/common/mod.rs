#![allow(dead_code)] // Each test binary uses a different part.

use md_store::*;
use md_types::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tempfile::TempDir;
use zeroize::Zeroizing;

/// A store in a temporary directory. Never touches the Keychain.
pub struct Fixture {
    pub dir: TempDir,
    pub secrets: Arc<MemorySecretStore>,
    pub store: Store,
}

impl Fixture {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let secrets = Arc::new(MemorySecretStore::new());
        let store = Store::open(&dir.path().join("data"), secrets.clone()).unwrap();
        Self {
            dir,
            secrets,
            store,
        }
    }

    pub fn data(&self) -> PathBuf {
        self.dir.path().join("data")
    }

    /// Closes the store and opens it again, as after a quit or crash.
    pub fn reopen(self) -> Self {
        let Self {
            dir,
            secrets,
            store,
        } = self;
        drop(store);
        let store = Store::open(&dir.path().join("data"), secrets.clone()).unwrap();
        Self {
            dir,
            secrets,
            store,
        }
    }

    pub fn meeting(&self, tracks: usize) -> (Meeting, Vec<Track>) {
        self.meeting_with(RecoveryPolicy::Recoverable, tracks)
    }

    pub fn meeting_with(&self, policy: RecoveryPolicy, tracks: usize) -> (Meeting, Vec<Track>) {
        self.store
            .create_meeting(new_meeting("Quarterly review"), policy, &new_tracks(tracks))
            .unwrap()
    }

    /// The database as an outsider with the key sees it.
    pub fn sql(&self) -> rusqlite::Connection {
        let key = self.secrets.get("database-key").unwrap().unwrap();
        let hex: String = key.iter().map(|b| format!("{b:02x}")).collect();
        let db = rusqlite::Connection::open(self.data().join("meeting-desk.db")).unwrap();
        db.execute_batch(&format!(
            "PRAGMA key = \"x'{hex}'\"; PRAGMA busy_timeout = 5000;"
        ))
        .unwrap();
        db
    }

    pub fn count(&self, sql: &str) -> i64 {
        self.sql().query_row(sql, [], |r| r.get(0)).unwrap()
    }

    pub fn block_file(&self, meeting: &str, track: u32, seq: u64) -> PathBuf {
        self.store
            .audio_dir()
            .join(meeting)
            .join(format!("t{track:03}-{seq:010}.mdab"))
    }
}

pub fn new_meeting(title: &str) -> NewMeeting {
    NewMeeting {
        title: title.into(),
        origin: MeetingOrigin::Recorded,
        source_name: None,
        language: None,
        expected_speakers: None,
    }
}

pub fn new_tracks(count: usize) -> Vec<NewTrack> {
    (0..count)
        .map(|i| NewTrack {
            label: format!("Mic {i}"),
            participant: None,
        })
        .collect()
}

pub const BLOCK: usize = 1600;

/// Block `seq` of a track: 100 ms of samples that differ per track and block.
pub fn pcm(track: u32, seq: u64) -> Vec<i16> {
    (0..BLOCK)
        .map(|i| (i as u64 * 31 + seq * 977 + u64::from(track) * 7919) as i16)
        .collect()
}

pub fn pcm_block(track: u32, seq: u64) -> PcmBlock {
    let start_us = seq as i64 * 100_000;
    PcmBlock {
        start_us,
        end_us: start_us + 100_000,
        gap_before: false,
        samples: Zeroizing::new(pcm(track, seq)),
    }
}

pub fn write_blocks(store: &Store, meeting: &str, track: &Track, count: u64) {
    let mut writer = store.block_writer(meeting, &track.id).unwrap();
    for seq in 0..count {
        writer.write(pcm_block(track.index, seq)).unwrap();
    }
}

pub fn segment(start_ms: i64, speaker: Option<usize>, text: &str) -> NewSegment {
    NewSegment {
        track_index: 0,
        start_ms,
        end_ms: start_ms + 1000,
        speaker,
        text: text.into(),
        language: Some("en".into()),
        review: vec![],
    }
}

pub fn speakers(count: usize) -> Vec<NewSpeaker> {
    (1..=count)
        .map(|i| NewSpeaker {
            name: format!("Speaker {i}"),
        })
        .collect()
}

pub fn files_under(dir: &Path) -> Vec<PathBuf> {
    let mut found = vec![];
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(files_under(&path));
        }
        found.push(path);
    }
    found
}

pub fn code<T>(result: Result<T>) -> ErrorCode {
    match result {
        Ok(_) => panic!("expected an error"),
        Err(e) => e.code,
    }
}

pub fn used(id: &str) -> UsedModel {
    UsedModel {
        id: id.into(),
        name: Some(format!("The {id} model")),
    }
}

pub fn paragraph(text: &str) -> Value {
    json!({ "type": "paragraph", "content": [{ "type": "text", "text": text }] })
}

pub fn document(content: &[Value]) -> Value {
    json!({ "type": "doc", "content": content })
}

/// The start of a PNG, followed by bytes that tell pictures apart.
pub fn png(width: u32, height: u32, rest: &[u8]) -> Vec<u8> {
    let mut data = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    data.extend(width.to_be_bytes());
    data.extend(height.to_be_bytes());
    data.extend(rest);
    data
}

pub fn node(file: &NoteFile) -> Value {
    match file {
        NoteFile::Picture { id, width, height } => json!({
            "type": "picture", "attrs": { "id": id, "width": width, "height": height },
        }),
        NoteFile::Document { id, name, bytes } => json!({
            "type": "file", "attrs": { "id": id, "name": name, "bytes": bytes },
        }),
    }
}

pub fn id_of(file: &NoteFile) -> &str {
    match file {
        NoteFile::Picture { id, .. } | NoteFile::Document { id, .. } => id,
    }
}
