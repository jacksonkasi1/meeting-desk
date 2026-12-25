-- A finished meeting can be recorded further. Each time adds a part, whose
-- tracks come after those the meeting has. The first part is 0.
ALTER TABLE meeting_tracks ADD COLUMN part INTEGER NOT NULL DEFAULT 0;
-- The audio of this track went with the key that sealed it, before the meeting
-- got a new key for a further part. No block of it is expected any more.
ALTER TABLE meeting_tracks ADD COLUMN erased INTEGER NOT NULL DEFAULT 0;

-- Meetings with parts whose words are not in the transcript yet, from the
-- moment the first of them is recorded. Until then the audio of these parts
-- is the only record of what was said.
CREATE TABLE unwritten_parts (
    meeting_id         TEXT PRIMARY KEY REFERENCES meetings(id) ON DELETE CASCADE,
    first_part         INTEGER NOT NULL,
    -- What the meeting goes back to if nothing was recorded after all.
    status_before      TEXT NOT NULL,
    duration_before_ms INTEGER NOT NULL
) STRICT;
