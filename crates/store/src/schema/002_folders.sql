CREATE TABLE folders (
    id            TEXT PRIMARY KEY,
    name          TEXT NOT NULL,
    -- Normalised name, so that "Board" and "board" are one folder.
    name_key      TEXT NOT NULL UNIQUE,
    created_at_ms INTEGER NOT NULL
);

-- Deleting a folder keeps its meetings.
ALTER TABLE meetings ADD COLUMN folder_id TEXT REFERENCES folders(id) ON DELETE SET NULL;
CREATE INDEX meetings_folder ON meetings(folder_id);
