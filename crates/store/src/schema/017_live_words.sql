-- The words heard while a meeting was recorded, from the moment they are
-- heard until its transcript is written. They are what there is to read
-- meanwhile, and all there is if the transcript is never written.
CREATE TABLE live_words (
    meeting_id  TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
    -- In the order spoken. A line heard better replaces the one it had.
    line        INTEGER NOT NULL,
    start_ms    INTEGER NOT NULL,
    text        TEXT NOT NULL,
    text_search TEXT NOT NULL,
    -- A guess, as JSON. NULL when nobody could be told apart.
    speaker     TEXT,
    PRIMARY KEY (meeting_id, line)
) STRICT, WITHOUT ROWID;
