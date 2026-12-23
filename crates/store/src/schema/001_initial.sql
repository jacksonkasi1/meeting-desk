CREATE TABLE application_settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE meetings (
    id                TEXT PRIMARY KEY,
    title             TEXT NOT NULL,
    -- Normalised copy used by search; see search.rs.
    title_search      TEXT NOT NULL,
    origin            TEXT NOT NULL,
    source_name       TEXT,
    created_at_ms     INTEGER NOT NULL,
    duration_ms       INTEGER NOT NULL DEFAULT 0,
    status            TEXT NOT NULL,
    audio_state       TEXT NOT NULL DEFAULT 'available',
    recovery          TEXT NOT NULL,
    -- Managed audio directory; NULL is the one in the data directory.
    audio_root        TEXT,
    language          TEXT,
    expected_speakers INTEGER,
    speech_model      TEXT,
    speaker_model     TEXT
);
CREATE INDEX meetings_created ON meetings(created_at_ms);

CREATE TABLE meeting_tracks (
    id              TEXT PRIMARY KEY,
    meeting_id      TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
    track_index     INTEGER NOT NULL,
    label           TEXT NOT NULL,
    participant     TEXT,
    -- Set at the first write. A second writer could repeat a nonce.
    writer_used     INTEGER NOT NULL DEFAULT 0,
    -- Set when recording finishes; any other number of blocks is an error.
    expected_blocks INTEGER,
    UNIQUE (meeting_id, track_index)
);

-- Only recoverable keys, wrapped by the Keychain's audio-wrapping-key.
CREATE TABLE audio_keys (
    meeting_id TEXT PRIMARY KEY REFERENCES meetings(id) ON DELETE CASCADE,
    wrapped    BLOB NOT NULL
);

CREATE TABLE audio_chunks (
    meeting_id  TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
    track_index INTEGER NOT NULL,
    seq         INTEGER NOT NULL,
    start_us    INTEGER NOT NULL,
    end_us      INTEGER NOT NULL,
    samples     INTEGER NOT NULL,
    gap_before  INTEGER NOT NULL,
    bytes       INTEGER NOT NULL,
    -- Recovery found the file missing or unreadable.
    damaged     INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (meeting_id, track_index, seq)
) WITHOUT ROWID;

CREATE TABLE processing_jobs (
    id            TEXT PRIMARY KEY,
    meeting_id    TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
    state         TEXT NOT NULL,
    progress      REAL,
    elapsed_ms    INTEGER NOT NULL DEFAULT 0,
    remaining_ms  INTEGER,
    attempt       INTEGER NOT NULL DEFAULT 1,
    error         TEXT,
    -- Queue position; a retry goes to the back.
    position      INTEGER NOT NULL,
    created_at_ms INTEGER NOT NULL
);
CREATE INDEX jobs_queue ON processing_jobs(state, position);
CREATE INDEX jobs_meeting ON processing_jobs(meeting_id, position);
-- At most one unfinished job per meeting.
CREATE UNIQUE INDEX jobs_open ON processing_jobs(meeting_id)
    WHERE state IN ('queued', 'preparing', 'transcribing', 'identifying_speakers', 'aligning');

CREATE TABLE processing_checkpoints (
    id     INTEGER PRIMARY KEY,
    job_id TEXT NOT NULL REFERENCES processing_jobs(id) ON DELETE CASCADE,
    stage  TEXT NOT NULL,
    key    TEXT NOT NULL,
    value  BLOB NOT NULL,
    UNIQUE (job_id, stage, key)
);

CREATE TABLE speakers (
    id          TEXT PRIMARY KEY,
    meeting_id  TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
    name        TEXT NOT NULL,
    renamed     INTEGER NOT NULL DEFAULT 0,
    color       INTEGER NOT NULL,
    -- Merged speakers stay so undo and original_speaker_id keep working.
    merged_into TEXT
);
CREATE INDEX speakers_meeting ON speakers(meeting_id);

CREATE TABLE transcript_segments (
    id                  TEXT PRIMARY KEY,
    meeting_id          TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
    position            INTEGER NOT NULL,
    track_index         INTEGER NOT NULL,
    start_ms            INTEGER NOT NULL,
    end_ms              INTEGER NOT NULL,
    speaker_id          TEXT,
    original_speaker_id TEXT,
    text                TEXT NOT NULL,
    text_search         TEXT NOT NULL,
    edited              INTEGER NOT NULL DEFAULT 0,
    language            TEXT,
    review              TEXT NOT NULL
);
CREATE INDEX segments_meeting ON transcript_segments(meeting_id, start_ms, position);
CREATE INDEX segments_speaker ON transcript_segments(speaker_id);

-- One row per reversible edit, holding what it replaced.
CREATE TABLE transcript_revisions (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    meeting_id TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
    at_ms      INTEGER NOT NULL,
    before     TEXT NOT NULL
);
CREATE INDEX revisions_meeting ON transcript_revisions(meeting_id);

-- Meeting id has no foreign key: the event outlives the meeting.
CREATE TABLE audit_events (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    at_ms      INTEGER NOT NULL,
    kind       TEXT NOT NULL,
    meeting_id TEXT,
    detail     TEXT NOT NULL
);

-- Encrypted files of deleted meetings whose drive was not connected.
CREATE TABLE pending_removals (
    meeting_id TEXT PRIMARY KEY,
    audio_root TEXT
);
