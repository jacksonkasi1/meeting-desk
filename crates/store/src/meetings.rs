use crate::crypto::Key;
use crate::db::{name_of, named};
use crate::error::{self, invalid, not_found, R};
use crate::search::{excerpt, fold, needle};
use crate::store::now_ms;
use crate::{jobs, notes, os, summaries, Store};
use md_types::{
    Meeting, MeetingListItem, MeetingOrigin, MeetingQuery, MeetingStatus, RecoveryPolicy, Result,
    Track,
};
use rusqlite::{params, Connection, OptionalExtension, Row, Statement};
use uuid::Uuid;

const MAX_NAME: usize = 300;
pub(crate) const MAX_TRACKS: usize = 64;

#[derive(Debug, Clone)]
pub struct NewMeeting {
    /// The application's suggestion or the name of the file. One that a person
    /// chooses is saved with `rename_meeting`.
    pub title: String,
    pub origin: MeetingOrigin,
    /// File name only, never a path.
    pub source_name: Option<String>,
    pub language: Option<String>,
    pub expected_speakers: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct NewTrack {
    pub label: String,
    pub participant: Option<String>,
}

pub(crate) const COLUMNS: &str =
    "m.id, m.title, m.origin, m.source_name, m.created_at_ms, m.duration_ms, m.status,
    m.audio_state, m.language, m.expected_speakers,
    (SELECT count(*) FROM speakers s WHERE s.meeting_id = m.id AND s.merged_into IS NULL),
    (SELECT count(*) FROM meeting_tracks t WHERE t.meeting_id = m.id),
    m.speech_model, m.speaker_model, m.folder_id";

pub(crate) fn from_row(r: &Row) -> rusqlite::Result<Meeting> {
    Ok(Meeting {
        id: r.get(0)?,
        title: r.get(1)?,
        origin: named(r, 2)?,
        source_name: r.get(3)?,
        created_at_ms: r.get(4)?,
        duration_ms: r.get(5)?,
        status: named(r, 6)?,
        audio_state: named(r, 7)?,
        language: r.get(8)?,
        expected_speakers: r.get(9)?,
        speaker_count: r.get(10)?,
        track_count: r.get(11)?,
        speech_model: r.get(12)?,
        speaker_model: r.get(13)?,
        folder_id: r.get(14)?,
    })
}

/// One in the Trash counts as gone.
pub(crate) fn load(db: &Connection, id: &str) -> R<Meeting> {
    let sql =
        format!("SELECT {COLUMNS} FROM meetings m WHERE m.id = ?1 AND m.trashed_at_ms IS NULL");
    Ok(db.prepare_cached(&sql)?.query_row([id], from_row)?)
}

/// Trims a title or a person's name and refuses blank or absurd ones.
pub(crate) fn clean_name(name: &str) -> Result<&str> {
    let name = name.trim();
    if name.is_empty() {
        return Err(invalid("Enter a name."));
    }
    if name.chars().count() > MAX_NAME {
        return Err(invalid("That name is too long."));
    }
    Ok(name)
}

/// Who gave a meeting its title.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TitleSource {
    Automatic,
    Person,
}

/// Returns whether the title was set. A person's title is only ever replaced
/// by a person.
pub(crate) fn set_title(db: &Connection, id: &str, title: &str, by: TitleSource) -> R<bool> {
    let source = match by {
        TitleSource::Automatic => "automatic",
        TitleSource::Person => "person",
    };
    let rows = db.execute(
        "UPDATE meetings SET title = ?2, title_search = ?3, title_source = ?4
         WHERE id = ?1 AND (?4 = 'person' OR title_source <> 'person')",
        (id, title, fold(title), source),
    )?;
    Ok(rows > 0)
}

/// Fails when an UPDATE or DELETE by id matched nothing.
pub(crate) fn found(rows: usize) -> R<()> {
    if rows == 0 {
        Err(not_found().into())
    } else {
        Ok(())
    }
}

impl Store {
    /// Creates the meeting, its tracks, audio folder and audio key. Imports
    /// may start without tracks and get them from `reset_audio`. Recorded
    /// meetings start as `Recording`, imported ones as `Queued`.
    pub fn create_meeting(
        &self,
        new: NewMeeting,
        recovery: RecoveryPolicy,
        tracks: &[NewTrack],
    ) -> Result<(Meeting, Vec<Track>)> {
        let title = clean_name(&new.title)?;
        check_tracks(tracks)?;
        let id = Uuid::new_v4().to_string();
        let key = Key::generate()?;
        let wrapped = self.wrap_key(&key, recovery, &id)?;
        let root = self.custom_root();
        let dir = self.audio_root(root.as_deref()).join(&id);
        os::private_dir(&dir).map_err(|e| error::io(&e))?;

        let status = match new.origin {
            MeetingOrigin::Recorded => MeetingStatus::Recording,
            MeetingOrigin::Imported => MeetingStatus::Queued,
        };
        let created = self.0.write(|tx| {
            tx.execute(
                "INSERT INTO meetings (id, title, title_search, origin, source_name, created_at_ms,
                     status, recovery, audio_root, language, expected_speakers, title_source)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'default')",
                params![
                    id,
                    title,
                    fold(title),
                    name_of(&new.origin),
                    new.source_name,
                    now_ms(),
                    name_of(&status),
                    name_of(&recovery),
                    root,
                    new.language,
                    new.expected_speakers
                ],
            )?;
            insert_audio(tx, &id, wrapped.as_deref(), tracks)?;
            Ok((load(tx, &id)?, load_tracks(tx, &id)?))
        });
        if created.is_ok() {
            self.keep_memory_key(&id, key, recovery);
        } else {
            let _ = std::fs::remove_dir(&dir);
        }
        created
    }

    pub fn meeting(&self, id: &str) -> Result<Meeting> {
        self.0.read(|db| load(db, id))
    }

    pub fn tracks(&self, meeting_id: &str) -> Result<Vec<Track>> {
        self.0.read(|db| {
            load(db, meeting_id)?;
            load_tracks(db, meeting_id)
        })
    }

    /// Newest first. Blank query text matches everything.
    pub fn list_meetings(&self, query: &MeetingQuery) -> Result<Vec<MeetingListItem>> {
        let needle = needle(query.text.as_deref());
        let statuses = crate::db::to_json(&query.statuses)?;
        let sql = format!(
            "SELECT {COLUMNS},
                 CASE WHEN ?1 IS NULL THEN 0 ELSE
                     (SELECT count(*) FROM transcript_segments g
                      WHERE g.meeting_id = m.id AND instr(g.text_search, ?1) > 0)
                     + (SELECT count(*) FROM live_words w
                        WHERE w.meeting_id = m.id AND instr(w.text_search, ?1) > 0)
                     + (SELECT count(*) FROM note_texts b
                        WHERE b.meeting_id = m.id AND instr(b.text_search, ?1) > 0)
                     + (SELECT count(*) FROM summaries s
                        WHERE s.meeting_id = m.id AND instr(s.doc_search, ?1) > 0) END,
                 ?1 IS NULL OR instr(m.title_search, ?1) > 0,
                 {}
             FROM meetings m {}
             WHERE m.trashed_at_ms IS NULL
               AND (?2 = '[]' OR m.status IN (SELECT value FROM json_each(?2)))
               AND (?3 IS NULL OR m.created_at_ms >= ?3)
               AND (?4 IS NULL OR m.created_at_ms <= ?4)
               AND (?5 IS NULL OR m.folder_id = ?5)
             ORDER BY m.created_at_ms DESC, m.rowid DESC",
            jobs::COLUMNS,
            jobs::LATEST_OF_M
        );
        self.0.read(|db| {
            let mut statement = db.prepare_cached(&sql)?;
            let rows = statement.query_map(
                (
                    &needle,
                    &statuses,
                    query.from_ms,
                    query.to_ms,
                    &query.folder_id,
                ),
                |r| {
                    let job = jobs::from_columns_if_any(r, 17)?;
                    Ok((from_row(r)?, r.get::<_, u32>(15)?, r.get(16)?, job))
                },
            )?;
            // Prepared once for all meetings that match; see `first_match`.
            let mut said = db.prepare(FIRST_MATCH)?;
            let mut items = vec![];
            for row in rows {
                let (meeting, match_count, title_matches, job): (_, _, bool, _) = row?;
                if match_count == 0 && !title_matches {
                    continue;
                }
                let match_excerpt = match &needle {
                    Some(needle) if match_count > 0 => {
                        let mut found = first_match(&mut said, &meeting.id, needle)?;
                        for find in [notes::first_match, summaries::first_match] {
                            if found.is_none() {
                                found = find(db, &meeting.id, needle)?;
                            }
                        }
                        found
                    }
                    _ => None,
                };
                items.push(MeetingListItem {
                    meeting,
                    job,
                    match_count,
                    match_excerpt,
                });
            }
            Ok(items)
        })
    }

    /// Whether an automatic title may be used: no person has given one.
    pub fn title_is_free(&self, id: &str) -> Result<bool> {
        self.0.read(|db| {
            let sql = "SELECT title_source <> 'person' FROM meetings WHERE id = ?1";
            Ok(db.query_row(sql, [id], |r| r.get(0))?)
        })
    }

    /// A title from a person. No automatic one replaces it.
    pub fn rename_meeting(&self, id: &str, title: &str) -> Result<()> {
        let title = clean_name(title)?;
        self.0.write(|tx| {
            load(tx, id)?;
            let renamed = set_title(tx, id, title, TitleSource::Person)?;
            found(usize::from(renamed))
        })
    }

    /// The language of the next transcript. None recognises it automatically.
    pub fn set_meeting_language(&self, id: &str, language: Option<&str>) -> Result<()> {
        let sql = "UPDATE meetings SET language = ?2 WHERE id = ?1";
        self.0.write(|tx| found(tx.execute(sql, (id, language))?))
    }

    /// Adds tracks to a recording in progress, after those it has, and returns
    /// the new ones. Each gets its own number, which is part of every block's
    /// nonce, so blocks of different tracks can never share one. They belong
    /// to the part that is being recorded.
    pub fn add_tracks(&self, meeting_id: &str, new: &[NewTrack]) -> Result<Vec<Track>> {
        self.0.write(|tx| {
            let recording = load(tx, meeting_id)?.status == MeetingStatus::Recording;
            let (part, finished): (u32, bool) = tx.query_row(
                "SELECT coalesce(max(part), 0), coalesce(max(expected_blocks IS NOT NULL), 0)
                 FROM meeting_tracks WHERE meeting_id = ?1 AND part =
                     (SELECT max(part) FROM meeting_tracks WHERE meeting_id = ?1)",
                [meeting_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            if !recording || finished {
                return Err(error::state("This recording has already ended.").into());
            }
            let existing = load_tracks(tx, meeting_id)?.len();
            if existing + new.len() > MAX_TRACKS {
                return Err(invalid(
                    "The microphones were changed too many times in this recording.",
                )
                .into());
            }
            insert_tracks(tx, meeting_id, existing, part, new)?;
            Ok(load_tracks(tx, meeting_id)?.split_off(existing))
        })
    }

    pub fn set_meeting_status(&self, id: &str, status: MeetingStatus) -> Result<()> {
        let sql = "UPDATE meetings SET status = ?2 WHERE id = ?1";
        self.0
            .write(|tx| found(tx.execute(sql, (id, name_of(&status)))?))
    }

    pub fn set_meeting_duration(&self, id: &str, duration_ms: i64) -> Result<()> {
        if duration_ms < 0 {
            return Err(invalid("A duration cannot be negative."));
        }
        let sql = "UPDATE meetings SET duration_ms = ?2 WHERE id = ?1";
        self.0
            .write(|tx| found(tx.execute(sql, (id, duration_ms))?))
    }

    /// Destroys the key, then the files, then every row including jobs and
    /// checkpoints. If the audio drive is not connected, its unreadable files
    /// are removed the next time the store opens with the drive present.
    pub fn delete_meeting(&self, id: &str) -> Result<()> {
        let mut writers = crate::store::lock(&self.0.writers);
        let root = self.destroy_key(&mut writers, id, false)?;
        let removed = self.remove_audio_files(root.as_deref(), id);
        self.0.write(|tx| {
            if removed.is_err() {
                tx.execute(
                    "INSERT OR REPLACE INTO pending_removals VALUES (?1, ?2)",
                    (id, &root),
                )?;
            }
            tx.execute("DELETE FROM meetings WHERE id = ?1", [id])?;
            crate::maintenance::record(tx, "meeting_deleted", Some(id), "")
        })?;
        self.0.truncate_wal()
    }
}

pub(crate) fn check_tracks(tracks: &[NewTrack]) -> Result<()> {
    if tracks.len() > MAX_TRACKS {
        return Err(invalid("A meeting can have at most 64 tracks."));
    }
    Ok(())
}

pub(crate) fn insert_audio(
    db: &Connection,
    meeting_id: &str,
    wrapped_key: Option<&[u8]>,
    tracks: &[NewTrack],
) -> R<()> {
    if let Some(wrapped) = wrapped_key {
        db.execute(
            "INSERT INTO audio_keys (meeting_id, wrapped) VALUES (?1, ?2)",
            (meeting_id, wrapped),
        )?;
    }
    insert_tracks(db, meeting_id, 0, 0, tracks)
}

/// `first` is the number of the first of them, and `part` the part of the
/// meeting they are recorded in.
pub(crate) fn insert_tracks(
    db: &Connection,
    meeting_id: &str,
    first: usize,
    part: u32,
    tracks: &[NewTrack],
) -> R<()> {
    for (index, track) in (first..).zip(tracks) {
        db.execute(
            "INSERT INTO meeting_tracks (id, meeting_id, track_index, label, participant, part)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            (
                Uuid::new_v4().to_string(),
                meeting_id,
                index,
                &track.label,
                &track.participant,
                part,
            ),
        )?;
    }
    Ok(())
}

pub(crate) fn load_tracks(db: &Connection, meeting_id: &str) -> R<Vec<Track>> {
    let mut statement = db.prepare_cached(
        "SELECT id, track_index, label, participant FROM meeting_tracks
         WHERE meeting_id = ?1 ORDER BY track_index",
    )?;
    let rows = statement.query_map([meeting_id], |r| {
        Ok(Track {
            id: r.get(0)?,
            index: r.get(1)?,
            label: r.get(2)?,
            participant: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// In the transcript, or in the words heard while recording until it exists.
const FIRST_MATCH: &str = "SELECT text FROM (
         SELECT text, 0 AS draft, start_ms, position FROM transcript_segments
         WHERE meeting_id = ?1 AND instr(text_search, ?2) > 0
         UNION ALL
         SELECT text, 1, start_ms, line FROM live_words
         WHERE meeting_id = ?1 AND instr(text_search, ?2) > 0)
     ORDER BY draft, start_ms, position LIMIT 1";

/// Takes a statement of [`FIRST_MATCH`] that the caller keeps: one taken from
/// the cache for each meeting is prepared anew each time.
fn first_match(said: &mut Statement<'_>, meeting_id: &str, needle: &str) -> R<Option<String>> {
    let text = said
        .query_row((meeting_id, needle), |r| r.get::<_, String>(0))
        .optional()?;
    Ok(text.map(|t| excerpt(&t, needle)))
}
