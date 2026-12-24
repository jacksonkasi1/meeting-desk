-- Asked for together with all others that had none. These come last and are
-- given up together.
ALTER TABLE summaries ADD COLUMN backlog INTEGER NOT NULL DEFAULT 0;
