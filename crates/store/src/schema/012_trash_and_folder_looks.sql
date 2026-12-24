-- How a folder looks. Names from md_types::FolderIcon and FolderColor.
ALTER TABLE folders ADD COLUMN icon TEXT NOT NULL DEFAULT 'folder';
ALTER TABLE folders ADD COLUMN color TEXT NOT NULL DEFAULT 'gray';

-- A meeting in the Trash. NULL for all others. The first is for people, by the
-- Mac's clock; the second is what trash_clock had counted, and decides.
ALTER TABLE meetings ADD COLUMN trashed_at_ms INTEGER;
ALTER TABLE meetings ADD COLUMN trashed_count_ms INTEGER;
CREATE INDEX meetings_trashed ON meetings(trashed_count_ms) WHERE trashed_at_ms IS NOT NULL;

-- Time as the Trash counts it, which a wrong clock cannot push ahead; see
-- crates/store/src/trash/clock.rs.
CREATE TABLE trash_clock (
    id         INTEGER PRIMARY KEY CHECK (id = 1),
    counted_ms INTEGER NOT NULL,
    -- What was read at that moment: the start of the Mac it belongs to, the
    -- time since then, and the clock on the wall.
    boot       TEXT NOT NULL,
    up_ms      INTEGER NOT NULL,
    wall_ms    INTEGER NOT NULL
);
