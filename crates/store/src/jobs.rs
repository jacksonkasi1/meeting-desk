use crate::db::{json, name_of, named, to_json};
use crate::error::{disposed, invalid, key_lost, state, R};
use crate::meetings;
use crate::store::now_ms;
use crate::Store;
use md_types::{AppError, AudioState, Job, JobState, Result};
use rusqlite::types::ValueRef;
use rusqlite::{Connection, OptionalExtension, Row};
use uuid::Uuid;
use zeroize::Zeroizing;

/// Checkpoints are window results, not audio. This bounds one of them.
const MAX_CHECKPOINT: usize = 64 * 1024 * 1024;

/// `None` leaves a field alone; `Some(None)` clears it.
#[derive(Debug, Clone, Default)]
pub struct JobUpdate {
    pub state: Option<JobState>,
    pub progress: Option<Option<f32>>,
    pub remaining_ms: Option<Option<i64>>,
    pub error: Option<Option<AppError>>,
    pub add_elapsed_ms: Option<i64>,
}

/// An unfinished import keeps the "import"/"source" checkpoint. It can start
/// over from the source file, so it does not need its stored audio. Jobs of
/// meetings in the Trash are not shown and cannot be tried again.
pub(crate) const COLUMNS: &str = "j.id, j.meeting_id, m.title, m.duration_ms, j.state, j.progress,
        j.elapsed_ms, j.remaining_ms, j.attempt, j.error, m.audio_state, j.created_at_ms,
        EXISTS (SELECT 1 FROM processing_checkpoints c
                WHERE c.job_id = j.id AND c.stage = 'import' AND c.key = 'source')";

fn select() -> String {
    format!(
        "SELECT {COLUMNS}
         FROM processing_jobs j JOIN meetings m ON m.id = j.meeting_id AND m.trashed_at_ms IS NULL"
    )
}

/// The newest job of meeting `m`, for a query that lists meetings: one query
/// for each meeting takes a hundred times as long.
pub(crate) const LATEST_OF_M: &str = "LEFT JOIN processing_jobs j ON j.id =
        (SELECT id FROM processing_jobs WHERE meeting_id = m.id ORDER BY position DESC LIMIT 1)";

fn from_row(r: &Row) -> rusqlite::Result<Job> {
    from_columns(r, 0)
}

/// A job from [`COLUMNS`], which begin at column `at`.
pub(crate) fn from_columns(r: &Row, at: usize) -> rusqlite::Result<Job> {
    let state: JobState = named(r, at + 4)?;
    let has_audio = named::<AudioState>(r, at + 10)? == AudioState::Available;
    let has_source: bool = r.get(at + 12)?;
    let error = match r.get_ref(at + 9)? {
        ValueRef::Null => None,
        _ => Some(json(r, at + 9)?),
    };
    Ok(Job {
        id: r.get(at)?,
        meeting_id: r.get(at + 1)?,
        meeting_title: r.get(at + 2)?,
        audio_ms: r.get(at + 3)?,
        state,
        progress: r.get(at + 5)?,
        elapsed_ms: r.get(at + 6)?,
        remaining_ms: r.get(at + 7)?,
        attempt: r.get(at + 8)?,
        error,
        can_retry: retryable(state) && (has_audio || has_source),
        created_at_ms: r.get(at + 11)?,
        waits_for: None,
    })
}

/// The same, or None where a meeting has no job.
pub(crate) fn from_columns_if_any(r: &Row, at: usize) -> rusqlite::Result<Option<Job>> {
    match r.get_ref(at)? {
        ValueRef::Null => Ok(None),
        _ => from_columns(r, at).map(Some),
    }
}

fn retryable(state: JobState) -> bool {
    matches!(
        state,
        JobState::Failed | JobState::Cancelled | JobState::Interrupted
    )
}

fn load(db: &Connection, id: &str) -> R<Job> {
    Ok(db
        .prepare_cached(&format!("{} WHERE j.id = ?1", select()))?
        .query_row([id], from_row)?)
}

pub(crate) fn latest(db: &Connection, meeting_id: &str) -> R<Option<Job>> {
    let sql = format!(
        "{} WHERE j.meeting_id = ?1 ORDER BY j.position DESC LIMIT 1",
        select()
    );
    Ok(db
        .prepare_cached(&sql)?
        .query_row([meeting_id], from_row)
        .optional()?)
}

fn require_audio(db: &Connection, meeting_id: &str) -> R<()> {
    match meetings::load(db, meeting_id)?.audio_state {
        AudioState::Available => Ok(()),
        AudioState::KeyLost => Err(key_lost().into()),
        AudioState::Disposed | AudioState::DisposalFailed => Err(disposed().into()),
    }
}

fn queue_again(db: &Connection, job: &Job) -> R<()> {
    if !job.can_retry {
        require_audio(db, &job.meeting_id)?;
        return Err(state("This job cannot be tried again.").into());
    }
    db.execute(
        "UPDATE processing_jobs SET state = 'queued', progress = NULL, remaining_ms = NULL,
             error = NULL, attempt = attempt + 1,
             position = (SELECT max(position) + 1 FROM processing_jobs)
         WHERE id = ?1",
        [&job.id],
    )?;
    Ok(())
}

impl Store {
    /// Returns the open job if there is one. A failed, cancelled or
    /// interrupted job is queued again and keeps its checkpoints; call
    /// `clear_checkpoints` to start over. Otherwise makes a new job.
    pub fn enqueue(&self, meeting_id: &str) -> Result<Job> {
        self.0.write(|tx| {
            let id = match latest(tx, meeting_id)? {
                Some(job) if retryable(job.state) => {
                    queue_again(tx, &job)?;
                    job.id
                }
                Some(job) if job.state != JobState::Completed => return Ok(job),
                _ => {
                    require_audio(tx, meeting_id)?;
                    let id = Uuid::new_v4().to_string();
                    tx.execute(
                        "INSERT INTO processing_jobs (id, meeting_id, state, position, created_at_ms)
                         VALUES (?1, ?2, 'queued',
                                 (SELECT coalesce(max(position), 0) + 1 FROM processing_jobs), ?3)",
                        (&id, meeting_id, now_ms()),
                    )?;
                    id
                }
            };
            load(tx, &id)
        })
    }

    /// Queues a failed, cancelled or interrupted job again as a new attempt.
    /// Clears its error and keeps its checkpoints.
    pub fn requeue(&self, job_id: &str) -> Result<()> {
        self.0.write(|tx| queue_again(tx, &load(tx, job_id)?))
    }

    /// Every job in queue order, finished ones included.
    pub fn jobs(&self) -> Result<Vec<Job>> {
        self.0.read(|db| {
            let mut statement = db.prepare_cached(&format!("{} ORDER BY j.position", select()))?;
            let rows = statement.query_map([], from_row)?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
    }

    /// Whether a job waits for its turn.
    pub fn job_is_waiting(&self) -> Result<bool> {
        self.0.read(|db| {
            let sql = "SELECT EXISTS (SELECT 1 FROM processing_jobs WHERE state = 'queued')";
            Ok(db.query_row(sql, [], |r| r.get(0))?)
        })
    }

    pub fn job(&self, id: &str) -> Result<Job> {
        self.0.read(|db| load(db, id))
    }

    /// Moves the oldest queued job to `Preparing` and returns it. Two callers
    /// can never receive the same job.
    pub fn claim_next(&self) -> Result<Option<Job>> {
        self.0.write(|tx| {
            let id = tx
                .prepare_cached(
                    "UPDATE processing_jobs SET state = 'preparing'
                     WHERE id = (SELECT id FROM processing_jobs WHERE state = 'queued'
                                 ORDER BY position LIMIT 1)
                     RETURNING id",
                )?
                .query_row([], |r| r.get::<_, String>(0))
                .optional()?;
            id.map(|id| load(tx, &id)).transpose()
        })
    }

    /// The state of a completed, failed or cancelled job is final here, so a
    /// worker that has not noticed a cancellation cannot revive the job.
    pub fn update_job(&self, id: &str, update: JobUpdate) -> Result<()> {
        self.0.write(|tx| {
            let mut job = load(tx, id)?;
            if let Some(next) = update.state {
                let finished =
                    matches!(job.state, JobState::Completed | JobState::Failed | JobState::Cancelled);
                if finished && next != job.state {
                    return Err(state("This job has already finished.").into());
                }
                job.state = next;
            }
            if let Some(progress) = update.progress {
                job.progress = progress.filter(|p| p.is_finite()).map(|p| p.clamp(0.0, 1.0));
            }
            job.remaining_ms = update.remaining_ms.unwrap_or(job.remaining_ms);
            job.error = update.error.unwrap_or(job.error);
            job.elapsed_ms += update.add_elapsed_ms.unwrap_or(0).max(0);
            let error = job.error.as_ref().map(to_json).transpose()?;
            tx.execute(
                "UPDATE processing_jobs SET state = ?2, progress = ?3, remaining_ms = ?4, error = ?5,
                     elapsed_ms = ?6 WHERE id = ?1",
                (id, name_of(&job.state), job.progress, job.remaining_ms, error, job.elapsed_ms),
            )?;
            Ok(())
        })
    }

    /// Call once at start. Marks what a previous run left unfinished as
    /// `Interrupted`: running jobs, and meetings with no job waiting for them.
    /// Returns the number of meetings. Those still marked as recording are
    /// left for `recover_audio`.
    pub fn interrupted_on_startup(&self) -> Result<usize> {
        self.0.write(|tx| {
            tx.execute(
                "UPDATE processing_jobs SET state = 'interrupted', progress = NULL, remaining_ms = NULL
                 WHERE state IN ('preparing', 'transcribing', 'identifying_speakers', 'aligning')",
                [],
            )?;
            Ok(tx.execute(
                "UPDATE meetings SET status = 'interrupted'
                 WHERE status IN ('queued', 'processing') AND NOT EXISTS
                       (SELECT 1 FROM processing_jobs j
                        WHERE j.meeting_id = meetings.id AND j.state = 'queued')",
                [],
            )?)
        })
    }

    pub fn checkpoint(
        &self,
        job_id: &str,
        stage: &str,
        key: &str,
    ) -> Result<Option<Zeroizing<Vec<u8>>>> {
        self.0.read(|db| {
            Ok(db
                .prepare_cached(
                    "SELECT value FROM processing_checkpoints
                     WHERE job_id = ?1 AND stage = ?2 AND key = ?3",
                )?
                .query_row((job_id, stage, key), |r| r.get(0).map(Zeroizing::new))
                .optional()?)
        })
    }

    /// Saves or replaces one checkpoint.
    pub fn save_checkpoint(
        &self,
        job_id: &str,
        stage: &str,
        key: &str,
        value: &[u8],
    ) -> Result<()> {
        if value.len() > MAX_CHECKPOINT {
            return Err(invalid("A processing checkpoint is too large."));
        }
        self.0.write(|tx| {
            load(tx, job_id)?;
            tx.execute(
                "INSERT INTO processing_checkpoints (job_id, stage, key, value) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (job_id, stage, key) DO UPDATE SET value = excluded.value",
                (job_id, stage, key, value),
            )?;
            Ok(())
        })
    }

    /// One stage's checkpoints in the order their keys were first saved.
    pub fn checkpoints(
        &self,
        job_id: &str,
        stage: &str,
    ) -> Result<Vec<(String, Zeroizing<Vec<u8>>)>> {
        self.0.read(|db| {
            let mut statement = db.prepare_cached(
                "SELECT key, value FROM processing_checkpoints
                 WHERE job_id = ?1 AND stage = ?2 ORDER BY id",
            )?;
            let rows = statement.query_map((job_id, stage), |r| {
                Ok((r.get(0)?, Zeroizing::new(r.get(1)?)))
            })?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
    }

    pub fn clear_checkpoints(&self, job_id: &str) -> Result<()> {
        self.0.write(|tx| {
            tx.execute(
                "DELETE FROM processing_checkpoints WHERE job_id = ?1",
                [job_id],
            )?;
            Ok(())
        })
    }
}
