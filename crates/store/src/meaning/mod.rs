//! The index for searching by meaning: every meeting cut into pieces, each
//! with a vector that says what it is about. The vectors are made elsewhere.
//! See docs/architecture.md.

mod pieces;
mod vector;

use crate::db::{json, name_of, named, to_json};
use crate::error::{invalid, R};
use crate::store::now_ms;
use crate::{settings, Store};
use md_types::{MeetingPart, Result, SearchIndex, MEANING_SIZE};
use pieces::Piece;
use rusqlite::{Connection, OptionalExtension};
use std::collections::{HashMap, HashSet};
use std::time::Duration;

/// Bytes of a row beside its words and numbers, roughly.
const ROW: usize = 40;

/// Whether there is anything to find in a meeting `m`.
const SAYS_SOMETHING: &str = "(
    EXISTS (SELECT 1 FROM transcript_segments g WHERE g.meeting_id = m.id)
    OR EXISTS (SELECT 1 FROM note_texts n WHERE n.meeting_id = m.id)
    OR EXISTS (SELECT 1 FROM summaries s WHERE s.meeting_id = m.id AND s.content IS NOT NULL))";

/// What the index does not have yet of one meeting.
#[derive(Debug, Clone)]
pub struct UnreadMeeting {
    pub meeting_id: String,
    /// Texts to make vectors of. Empty when only the old ones have to go.
    pub texts: Vec<String>,
    number: i64,
    revision: i64,
    model: String,
    /// Those of `texts`, in the same order.
    pieces: Vec<Piece>,
    /// Of all pieces the meeting has now.
    digests: Vec<i64>,
}

/// A piece that is close to a question.
#[derive(Debug, Clone, PartialEq)]
pub struct NearPiece {
    pub meeting_id: String,
    pub part: MeetingPart,
    /// Ids of transcript segments, or numbers of blocks of the notes. None for
    /// a summary, which is meant as a whole.
    pub passages: Vec<String>,
    /// 1 at most.
    pub score: f32,
}

fn digests_of(db: &Connection, meeting: i64) -> R<HashSet<i64>> {
    let mut statement =
        db.prepare_cached("SELECT digest FROM meaning_pieces WHERE meeting = ?1")?;
    let rows = statement.query_map([meeting], |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn forget(db: &Connection, meeting: i64, except: &[i64]) -> R<()> {
    let except = to_json(&except)?;
    for table in ["meaning_pieces", "meaning_vectors"] {
        db.prepare_cached(&format!(
            "DELETE FROM {table} WHERE meeting = ?1
             AND digest NOT IN (SELECT value FROM json_each(?2))"
        ))?
        .execute((meeting, &except))?;
    }
    Ok(())
}

/// Meetings of the index, by their number in it, among `ids`. Those in the
/// Trash are never searched.
fn searched(db: &Connection, model: &str, ids: &[String]) -> R<HashMap<i64, String>> {
    let mut statement = db.prepare_cached(
        "SELECT k.id, k.meeting_id FROM meaning_meetings k
         JOIN meetings m ON m.id = k.meeting_id AND m.trashed_at_ms IS NULL
         WHERE k.model = ?1 AND k.bytes > 0
           AND k.meeting_id IN (SELECT value FROM json_each(?2))",
    )?;
    let rows = statement.query_map((model, to_json(&ids)?), |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

impl Store {
    /// The newest meeting of which `model` has not read everything, with at
    /// most `most` texts of it. Those that changed within `quiet` are left
    /// alone, because a person may still be writing, and so are those of
    /// `except`.
    pub fn next_unread(
        &self,
        model: &str,
        most: usize,
        quiet: Duration,
        except: &[String],
    ) -> Result<Option<UnreadMeeting>> {
        let now = now_ms();
        let before = now - quiet.as_millis() as i64;
        self.0.read(|db| {
            // One snapshot, so that the words are those of the revision.
            let db = db.unchecked_transaction()?;
            // CROSS JOIN keeps this order: few are unread.
            let sql = format!(
                "SELECT k.id, k.meeting_id, k.revision, k.model IS ?1
                 FROM meaning_meetings k CROSS JOIN meetings m ON m.id = k.meeting_id
                 WHERE (k.indexed IS NOT k.revision OR k.model IS NOT ?1)
                   AND (k.changed_at_ms <= ?2 OR k.changed_at_ms > ?3 + 1000)
                   AND m.trashed_at_ms IS NULL
                   AND k.meeting_id NOT IN (SELECT value FROM json_each(?4))
                   AND ({SAYS_SOMETHING} OR k.bytes > 0)
                 ORDER BY m.created_at_ms DESC, m.rowid DESC LIMIT 1"
            );
            let found: Option<(i64, String, i64, bool)> = db
                .prepare_cached(&sql)?
                .query_row((model, before, now, to_json(&except)?), |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
                })
                .optional()?;
            let Some((number, meeting_id, revision, same_model)) = found else {
                return Ok(None);
            };
            let mut known = match same_model {
                true => digests_of(&db, number)?,
                false => HashSet::new(),
            };
            let all = pieces::of(&db, &meeting_id)?;
            let digests: Vec<i64> = all.iter().map(Piece::digest).collect();
            let missing = all
                .into_iter()
                .zip(&digests)
                .filter(|(_, digest)| known.insert(**digest));
            let pieces: Vec<Piece> = missing.map(|(piece, _)| piece).take(most).collect();
            Ok(Some(UnreadMeeting {
                meeting_id,
                texts: pieces.iter().map(|p| p.text.clone()).collect(),
                number,
                revision,
                model: model.to_owned(),
                pieces,
                digests,
            }))
        })
    }

    /// Keeps one vector for each of its texts, and forgets what the meeting no
    /// longer says. Returns false, and keeps nothing, when the meeting has
    /// changed or gone meanwhile or the index is no longer wanted.
    pub fn save_meanings(&self, read: &UnreadMeeting, vectors: &[Vec<f32>]) -> Result<bool> {
        if vectors.len() != read.pieces.len() || vectors.iter().any(|v| v.len() != MEANING_SIZE) {
            return Err(invalid("The search model gave an unusable answer."));
        }
        self.0.write(|tx| {
            // In the same transaction, so that nothing comes after a cleaning.
            let settings = settings::load(tx)?;
            if !settings.search_by_meaning || settings.search_model != read.model {
                return Ok(false);
            }
            let model: Option<Option<String>> = tx
                .prepare_cached(
                    "SELECT k.model FROM meaning_meetings k JOIN meetings m ON m.id = k.meeting_id
                     WHERE k.id = ?1 AND k.meeting_id = ?2 AND k.revision = ?3
                       AND m.trashed_at_ms IS NULL",
                )?
                .query_row((read.number, &read.meeting_id, read.revision), |r| r.get(0))
                .optional()?;
            let Some(model) = model else {
                return Ok(false);
            };
            let same_model = model.as_ref() == Some(&read.model);
            forget(
                tx,
                read.number,
                if same_model { &read.digests } else { &[] },
            )?;
            for (piece, vector) in read.pieces.iter().zip(vectors) {
                let digest = piece.digest();
                tx.prepare_cached("INSERT OR REPLACE INTO meaning_pieces VALUES (?1, ?2, ?3, ?4)")?
                    .execute((
                        read.number,
                        digest,
                        name_of(&piece.part),
                        to_json(&piece.passages)?,
                    ))?;
                // One without a direction is close to nothing.
                let packed = vector::pack(vector).unwrap_or_default();
                tx.prepare_cached("INSERT OR REPLACE INTO meaning_vectors VALUES (?1, ?2, ?3)")?
                    .execute((read.number, digest, packed))?;
            }
            let known = digests_of(tx, read.number)?;
            let whole = read.digests.iter().all(|d| known.contains(d));
            tx.prepare_cached(
                "UPDATE meaning_meetings SET model = ?2, indexed = ?3, bytes =
                     (SELECT coalesce(sum(length(CAST(passages AS BLOB)) + ?4), 0)
                      FROM meaning_pieces WHERE meeting = ?1)
                     + (SELECT coalesce(sum(length(vector) + ?4), 0)
                        FROM meaning_vectors WHERE meeting = ?1)
                 WHERE id = ?1",
            )?
            .execute((
                read.number,
                &read.model,
                whole.then_some(read.revision),
                ROW,
            ))?;
            Ok(true)
        })
    }

    /// Whether [`Self::nearest_pieces`] could find anything there.
    pub fn has_meanings(&self, model: &str, meeting_ids: &[String]) -> Result<bool> {
        self.0
            .read(|db| Ok(!searched(db, model, meeting_ids)?.is_empty()))
    }

    /// The pieces closest to the vector of a question, closest first: of these
    /// meetings alone, and of one part of them if that is given.
    pub fn nearest_pieces(
        &self,
        model: &str,
        question: &[f32],
        meeting_ids: &[String],
        part: Option<MeetingPart>,
        limit: usize,
    ) -> Result<Vec<NearPiece>> {
        self.0.read(|db| {
            let db = db.unchecked_transaction()?;
            let mut meetings = searched(&db, model, meeting_ids)?;
            let mut vectors = db.prepare_cached(
                "SELECT digest, vector FROM meaning_vectors v WHERE meeting = ?1
                 AND (?2 IS NULL OR EXISTS (SELECT 1 FROM meaning_pieces p
                      WHERE p.meeting = v.meeting AND p.digest = v.digest AND p.part = ?2))",
            )?;
            let part = part.as_ref().map(name_of);
            let mut close: Vec<(f32, i64, i64)> = vec![];
            for meeting in meetings.keys() {
                let mut rows = vectors.query((meeting, &part))?;
                while let Some(row) = rows.next()? {
                    let packed = row.get_ref(1)?.as_blob().map_err(rusqlite::Error::from)?;
                    if let Some(score) = vector::closeness(question, packed) {
                        close.push((score, *meeting, row.get(0)?));
                    }
                }
            }
            // The numbers only make the order the same each time.
            close.sort_unstable_by(|a, b| {
                b.0.total_cmp(&a.0)
                    .then_with(|| (b.1, b.2).cmp(&(a.1, a.2)))
            });
            close.truncate(limit);
            let mut piece = db.prepare_cached(
                "SELECT part, passages FROM meaning_pieces WHERE meeting = ?1 AND digest = ?2",
            )?;
            let mut found = Vec::with_capacity(close.len());
            for (score, meeting, digest) in close {
                let (part, passages) =
                    piece.query_row((meeting, digest), |r| Ok((named(r, 0)?, json(r, 1)?)))?;
                found.push(NearPiece {
                    meeting_id: meetings.entry(meeting).or_default().clone(),
                    part,
                    passages,
                    score,
                });
            }
            Ok(found)
        })
    }

    /// How far the index is with `model`. The state is for the engine to say.
    pub fn search_index(&self, model: &str) -> Result<SearchIndex> {
        self.0.read(|db| {
            let sql = format!(
                "SELECT coalesce(sum(k.bytes), 0),
                     count(*) FILTER (WHERE m.trashed_at_ms IS NULL AND {SAYS_SOMETHING}
                                      AND k.model IS ?1 AND k.indexed IS k.revision),
                     count(*) FILTER (WHERE m.trashed_at_ms IS NULL AND {SAYS_SOMETHING})
                 FROM meaning_meetings k JOIN meetings m ON m.id = k.meeting_id"
            );
            Ok(db.prepare_cached(&sql)?.query_row([model], |r| {
                Ok(SearchIndex {
                    bytes: r.get(0)?,
                    indexed: r.get(1)?,
                    meetings: r.get(2)?,
                    ..SearchIndex::default()
                })
            })?)
        })
    }

    /// Deletes the index and turns searching by meaning off, both at once, so
    /// that whoever is still building it can save nothing afterwards.
    pub fn clear_search_index(&self) -> Result<()> {
        self.0.write(|tx| {
            let mut now = settings::load(tx)?;
            now.search_by_meaning = false;
            settings::save(tx, &now)?;
            tx.execute_batch(
                "DELETE FROM meaning_vectors;
                 DELETE FROM meaning_pieces;
                 UPDATE meaning_meetings SET indexed = NULL, model = NULL, bytes = 0;",
            )?;
            Ok(())
        })?;
        self.0.truncate_wal()
    }

    /// The names of those who speak in these meetings, with the meeting.
    pub fn speakers_in(&self, meeting_ids: &[String]) -> Result<Vec<(String, String)>> {
        self.0.read(|db| {
            let mut statement = db.prepare_cached(
                "SELECT s.meeting_id, s.name FROM speakers s
                 JOIN meetings m ON m.id = s.meeting_id AND m.trashed_at_ms IS NULL
                 WHERE s.merged_into IS NULL
                   AND s.meeting_id IN (SELECT value FROM json_each(?1))",
            )?;
            let rows =
                statement.query_map([to_json(&meeting_ids)?], |r| Ok((r.get(0)?, r.get(1)?)))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
    }
}
