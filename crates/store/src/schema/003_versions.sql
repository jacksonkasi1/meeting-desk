-- Full transcript snapshots for version history, separate from single-step undo.
CREATE TABLE transcript_versions (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    meeting_id  TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
    at_ms       INTEGER NOT NULL,
    label       TEXT NOT NULL,
    is_original INTEGER NOT NULL DEFAULT 0,
    snapshot    TEXT NOT NULL
);
CREATE INDEX versions_meeting ON transcript_versions(meeting_id, id DESC);
