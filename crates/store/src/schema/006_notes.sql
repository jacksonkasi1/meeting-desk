-- What a person wrote about a meeting. Tied to the meeting alone, so nothing
-- that happens to its audio or transcript can touch it.
CREATE TABLE note_pictures (
    id         TEXT PRIMARY KEY,
    meeting_id TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
    media_type TEXT NOT NULL,
    width      INTEGER NOT NULL,
    height     INTEGER NOT NULL,
    -- Last, so that reading the size does not read the picture.
    data       BLOB NOT NULL
);
CREATE INDEX note_pictures_meeting ON note_pictures(meeting_id);

-- One row per piece, in reading order: either text or a picture.
CREATE TABLE note_blocks (
    meeting_id  TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
    position    INTEGER NOT NULL,
    text        TEXT,
    -- Normalised copy used by search; see search.rs.
    text_search TEXT,
    picture_id  TEXT REFERENCES note_pictures(id),
    PRIMARY KEY (meeting_id, position),
    CHECK ((text IS NULL) = (text_search IS NULL)),
    CHECK ((text IS NULL) <> (picture_id IS NULL))
);
CREATE INDEX note_blocks_picture ON note_blocks(picture_id);
