-- The index for searching by meaning. A vector holds what was said in another
-- form, so it lives in this encrypted database and goes with its meeting.
CREATE TABLE meaning_meetings (
    id            INTEGER PRIMARY KEY,
    meeting_id    TEXT NOT NULL UNIQUE REFERENCES meetings(id) ON DELETE CASCADE,
    -- Counts every change of what can be found. The triggers below do that.
    revision      INTEGER NOT NULL DEFAULT 1,
    changed_at_ms INTEGER NOT NULL DEFAULT 0,
    -- The revision all pieces are of. NULL or another one: still to be read.
    indexed       INTEGER,
    -- The model that made the vectors. Those of two models say nothing about
    -- each other.
    model         TEXT,
    -- What the pieces take.
    bytes         INTEGER NOT NULL DEFAULT 0
);

-- One row for each piece of about 300 words.
CREATE TABLE meaning_pieces (
    meeting  INTEGER NOT NULL REFERENCES meaning_meetings(id) ON DELETE CASCADE,
    -- Of its part, words and passages, so that one that did not change is not
    -- read again.
    digest   INTEGER NOT NULL,
    -- 'transcript', 'summary' or 'notes'
    part     TEXT NOT NULL,
    -- As JSON: ids of transcript segments, or numbers of blocks of notes.
    passages TEXT NOT NULL,
    PRIMARY KEY (meeting, digest)
) WITHOUT ROWID;

-- Apart from the rest, because a search reads all of them.
CREATE TABLE meaning_vectors (
    meeting INTEGER NOT NULL REFERENCES meaning_meetings(id) ON DELETE CASCADE,
    digest  INTEGER NOT NULL,
    -- See crates/store/src/meaning/vector.rs.
    vector  BLOB NOT NULL,
    PRIMARY KEY (meeting, digest)
) WITHOUT ROWID;

INSERT INTO meaning_meetings (meeting_id) SELECT id FROM meetings;

-- Triggers, so that no way of changing a meeting can be forgotten.
CREATE TRIGGER meaning_meeting AFTER INSERT ON meetings
BEGIN
    INSERT INTO meaning_meetings (meeting_id) VALUES (NEW.id);
END;
CREATE TRIGGER meaning_title AFTER UPDATE OF title ON meetings
WHEN OLD.title IS NOT NEW.title
BEGIN
    UPDATE meaning_meetings SET revision = revision + 1,
        changed_at_ms = 1000 * unixepoch() WHERE meeting_id = NEW.id;
END;
CREATE TRIGGER meaning_words AFTER UPDATE OF text, speaker_id ON transcript_segments
WHEN OLD.text IS NOT NEW.text OR OLD.speaker_id IS NOT NEW.speaker_id
BEGIN
    UPDATE meaning_meetings SET revision = revision + 1,
        changed_at_ms = 1000 * unixepoch() WHERE meeting_id = NEW.meeting_id;
END;
CREATE TRIGGER meaning_added AFTER INSERT ON transcript_segments
BEGIN
    UPDATE meaning_meetings SET revision = revision + 1,
        changed_at_ms = 1000 * unixepoch() WHERE meeting_id = NEW.meeting_id;
END;
CREATE TRIGGER meaning_removed AFTER DELETE ON transcript_segments
BEGIN
    UPDATE meaning_meetings SET revision = revision + 1,
        changed_at_ms = 1000 * unixepoch() WHERE meeting_id = OLD.meeting_id;
END;
CREATE TRIGGER meaning_names AFTER UPDATE OF name ON speakers
WHEN OLD.name IS NOT NEW.name
BEGIN
    UPDATE meaning_meetings SET revision = revision + 1,
        changed_at_ms = 1000 * unixepoch() WHERE meeting_id = NEW.meeting_id;
END;
CREATE TRIGGER meaning_summary AFTER UPDATE OF content, doc ON summaries
WHEN OLD.content IS NOT NEW.content OR OLD.doc IS NOT NEW.doc
BEGIN
    UPDATE meaning_meetings SET revision = revision + 1,
        changed_at_ms = 1000 * unixepoch() WHERE meeting_id = NEW.meeting_id;
END;
CREATE TRIGGER meaning_summary_added AFTER INSERT ON summaries
WHEN NEW.content IS NOT NULL
BEGIN
    UPDATE meaning_meetings SET revision = revision + 1,
        changed_at_ms = 1000 * unixepoch() WHERE meeting_id = NEW.meeting_id;
END;
CREATE TRIGGER meaning_summary_removed AFTER DELETE ON summaries
WHEN OLD.content IS NOT NULL
BEGIN
    UPDATE meaning_meetings SET revision = revision + 1,
        changed_at_ms = 1000 * unixepoch() WHERE meeting_id = OLD.meeting_id;
END;
CREATE TRIGGER meaning_notes AFTER INSERT ON notes
BEGIN
    UPDATE meaning_meetings SET revision = revision + 1,
        changed_at_ms = 1000 * unixepoch() WHERE meeting_id = NEW.meeting_id;
END;
CREATE TRIGGER meaning_notes_removed AFTER DELETE ON notes
BEGIN
    UPDATE meaning_meetings SET revision = revision + 1,
        changed_at_ms = 1000 * unixepoch() WHERE meeting_id = OLD.meeting_id;
END;
