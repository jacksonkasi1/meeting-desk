-- A summary that a person changes becomes a document of the editor, like the
-- notes; see docs/notes.md. `content` stays what a model wrote.
ALTER TABLE summaries ADD COLUMN doc TEXT;
ALTER TABLE summaries ADD COLUMN edited_at_ms INTEGER;
-- The words of `doc`, and the normalised copy that is searched.
ALTER TABLE summaries ADD COLUMN doc_text TEXT;
ALTER TABLE summaries ADD COLUMN doc_search TEXT;
-- Counts every change, so that a window never saves over what it has not seen.
ALTER TABLE summaries ADD COLUMN revision INTEGER NOT NULL DEFAULT 0;

-- What was replaced, so that it can be brought back.
CREATE TABLE summary_versions (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    meeting_id   TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
    content      TEXT NOT NULL,
    doc          TEXT,
    edited_at_ms INTEGER,
    outdated     INTEGER NOT NULL
);
CREATE INDEX summary_versions_meeting ON summary_versions(meeting_id);

-- As for the summary itself; see 005_summaries.sql.
CREATE TRIGGER summary_version_words AFTER UPDATE OF text, speaker_id ON transcript_segments
WHEN OLD.text IS NOT NEW.text OR OLD.speaker_id IS NOT NEW.speaker_id
BEGIN
    UPDATE summary_versions SET outdated = 1 WHERE meeting_id = NEW.meeting_id AND outdated = 0;
END;
CREATE TRIGGER summary_version_added AFTER INSERT ON transcript_segments
BEGIN
    UPDATE summary_versions SET outdated = 1 WHERE meeting_id = NEW.meeting_id AND outdated = 0;
END;
CREATE TRIGGER summary_version_removed AFTER DELETE ON transcript_segments
BEGIN
    UPDATE summary_versions SET outdated = 1 WHERE meeting_id = OLD.meeting_id AND outdated = 0;
END;
CREATE TRIGGER summary_version_names AFTER UPDATE OF name ON speakers
WHEN OLD.name IS NOT NEW.name
BEGIN
    UPDATE summary_versions SET outdated = 1 WHERE meeting_id = NEW.meeting_id AND outdated = 0;
END;
