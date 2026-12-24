-- The notes of a meeting as one document of the editor; see docs/notes.md.
CREATE TABLE notes (
    meeting_id TEXT PRIMARY KEY REFERENCES meetings(id) ON DELETE CASCADE,
    doc        TEXT NOT NULL
);

-- What is searched: one row for each stretch of text between two pictures or
-- files, in reading order.
CREATE TABLE note_texts (
    meeting_id  TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
    position    INTEGER NOT NULL,
    text        TEXT NOT NULL,
    -- Normalised copy used by search; see search.rs.
    text_search TEXT NOT NULL,
    PRIMARY KEY (meeting_id, position)
);

CREATE TABLE note_files (
    id         TEXT PRIMARY KEY,
    meeting_id TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
    name       TEXT NOT NULL,
    media_type TEXT NOT NULL,
    bytes      INTEGER NOT NULL,
    -- Taken out when it was added. NULL when there was none to be had.
    text       TEXT,
    -- Last, so that reading the rest does not read the file.
    data       BLOB NOT NULL
);
CREATE INDEX note_files_meeting ON note_files(meeting_id);
