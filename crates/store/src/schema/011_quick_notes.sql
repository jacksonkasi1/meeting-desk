-- Notes that belong to no meeting until a person adds them to one; see
-- docs/floating.md. A deleted meeting leaves them, without the link.
CREATE TABLE quick_notes (
    id            TEXT PRIMARY KEY,
    -- The first line with text, or empty.
    title         TEXT NOT NULL,
    -- A document as in 009_notes_document.sql. NULL when nothing is written.
    doc           TEXT,
    -- Counts every change, so that a window never saves over what it has not seen.
    revision      INTEGER NOT NULL,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    meeting_id    TEXT REFERENCES meetings(id) ON DELETE SET NULL,
    -- Removed for good when the store next opens.
    deleted_at_ms INTEGER
);
CREATE INDEX quick_notes_meeting ON quick_notes(meeting_id);

-- As note_texts.
CREATE TABLE quick_note_texts (
    note_id     TEXT NOT NULL REFERENCES quick_notes(id) ON DELETE CASCADE,
    position    INTEGER NOT NULL,
    text        TEXT NOT NULL,
    text_search TEXT NOT NULL,
    PRIMARY KEY (note_id, position)
);

CREATE TABLE quick_note_versions (
    note_id     TEXT NOT NULL REFERENCES quick_notes(id) ON DELETE CASCADE,
    version     INTEGER NOT NULL,
    -- When it was written, and when something else took its place.
    saved_at_ms INTEGER NOT NULL,
    kept_at_ms  INTEGER NOT NULL,
    -- How it starts, so that a list need not read every document.
    excerpt     TEXT NOT NULL,
    doc         TEXT NOT NULL,
    PRIMARY KEY (note_id, version)
);

-- As note_pictures and note_files.
CREATE TABLE quick_note_pictures (
    id         TEXT PRIMARY KEY,
    note_id    TEXT NOT NULL REFERENCES quick_notes(id) ON DELETE CASCADE,
    media_type TEXT NOT NULL,
    width      INTEGER NOT NULL,
    height     INTEGER NOT NULL,
    data       BLOB NOT NULL
);
CREATE INDEX quick_note_pictures_note ON quick_note_pictures(note_id);

CREATE TABLE quick_note_files (
    id         TEXT PRIMARY KEY,
    note_id    TEXT NOT NULL REFERENCES quick_notes(id) ON DELETE CASCADE,
    name       TEXT NOT NULL,
    media_type TEXT NOT NULL,
    bytes      INTEGER NOT NULL,
    text       TEXT,
    data       BLOB NOT NULL
);
CREATE INDEX quick_note_files_note ON quick_note_files(note_id);

-- How a person left the window.
CREATE TABLE quick_desk (
    id   INTEGER PRIMARY KEY CHECK (id = 1),
    desk TEXT NOT NULL
);
