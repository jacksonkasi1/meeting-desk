-- Names of the models that made transcripts. They outlive the models.
CREATE TABLE model_names (
    id   TEXT PRIMARY KEY,
    name TEXT NOT NULL
);
-- Until now a new transcript cleared the history, so every saved version came
-- from the models noted with its meeting.
UPDATE transcript_versions SET snapshot = json_set(
    snapshot,
    '$.speech_model', (SELECT speech_model FROM meetings WHERE id = meeting_id),
    '$.speaker_model', (SELECT speaker_model FROM meetings WHERE id = meeting_id)
);
