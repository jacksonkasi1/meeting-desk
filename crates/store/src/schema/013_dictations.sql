-- What was dictated, only where a person chose to keep it. At most
-- dictations::MOST, and none older than dictations::DAYS.
CREATE TABLE dictations (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    created_at_ms INTEGER NOT NULL,
    -- The app it was for, as people see it. NULL if it is unknown.
    app           TEXT,
    text          TEXT NOT NULL,
    -- Before a text model improved it. NULL if it is the same.
    spoken        TEXT,
    text_search   TEXT NOT NULL
);
CREATE INDEX dictations_created ON dictations(created_at_ms);
