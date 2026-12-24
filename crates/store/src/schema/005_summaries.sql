-- Who gave a meeting its title: 'default' (the app or a file name),
-- 'automatic' (written from what was said) or 'person'.
ALTER TABLE meetings ADD COLUMN title_source TEXT NOT NULL DEFAULT 'person';

-- Titles that can only be the app's own: "Monday meeting, 22 Dec, 10:30 AM",
-- the name for a recording without one, and the names of imported files.
-- CHAR(8239) is the narrow space some systems put before AM and PM.
UPDATE meetings SET title_source = 'default'
WHERE title = 'Untitled meeting'
   OR (origin = 'imported' AND (
        title = source_name
        OR (substr(source_name, 1, length(title) + 1) = title || '.'
            AND instr(substr(source_name, length(title) + 2), '.') = 0)))
   OR (origin = 'recorded'
       AND length(title) <= 48
       AND substr(title, 1, instr(title, ' ') - 1) IN
           ('Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday')
       AND substr(title, instr(title, ' ')) GLOB ' meeting, *[0-9]*, [0-9]*[:.][0-9][0-9]*'
       AND (replace(title, char(8239), ' ') GLOB '*[0-9][:.][0-9][0-9]'
            OR replace(title, char(8239), ' ') GLOB '*[0-9][:.][0-9][0-9] [AaPp][Mm]'
            OR replace(title, char(8239), ' ') GLOB '*[0-9][:.][0-9][0-9] [ap].m.'));

-- At most one summary per meeting. A row also stands for one that is waiting
-- or has failed, with the content of an earlier one if there is any.
CREATE TABLE summaries (
    meeting_id TEXT PRIMARY KEY REFERENCES meetings(id) ON DELETE CASCADE,
    -- 'idle', 'waiting' or 'failed'
    state      TEXT NOT NULL DEFAULT 'idle',
    error      TEXT,
    -- A person asked for it, rather than the application on its own.
    asked      INTEGER NOT NULL DEFAULT 0,
    position   INTEGER NOT NULL DEFAULT 0,
    content    TEXT,
    outdated   INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX summaries_waiting ON summaries(position) WHERE state = 'waiting';

-- Triggers, so that no way of changing a transcript can be forgotten. A flag
-- or a checked passage changes neither words nor speakers.
CREATE TRIGGER summary_words AFTER UPDATE OF text, speaker_id ON transcript_segments
WHEN OLD.text IS NOT NEW.text OR OLD.speaker_id IS NOT NEW.speaker_id
BEGIN
    UPDATE summaries SET outdated = 1 WHERE meeting_id = NEW.meeting_id AND outdated = 0;
END;
CREATE TRIGGER summary_added AFTER INSERT ON transcript_segments
BEGIN
    UPDATE summaries SET outdated = 1 WHERE meeting_id = NEW.meeting_id AND outdated = 0;
END;
CREATE TRIGGER summary_removed AFTER DELETE ON transcript_segments
BEGIN
    UPDATE summaries SET outdated = 1 WHERE meeting_id = OLD.meeting_id AND outdated = 0;
END;
CREATE TRIGGER summary_names AFTER UPDATE OF name ON speakers
WHEN OLD.name IS NOT NEW.name
BEGIN
    UPDATE summaries SET outdated = 1 WHERE meeting_id = NEW.meeting_id AND outdated = 0;
END;
