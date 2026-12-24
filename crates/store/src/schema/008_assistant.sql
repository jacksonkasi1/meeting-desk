-- Conversations with the Assistant.
CREATE TABLE conversations (
    id            TEXT PRIMARY KEY,
    title         TEXT NOT NULL,
    -- Of the latest question, as JSON.
    scope         TEXT NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

CREATE TABLE messages (
    id              TEXT PRIMARY KEY,
    conversation_id TEXT NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
    position        INTEGER NOT NULL,
    -- 'person' or 'assistant'
    role            TEXT NOT NULL,
    at_ms           INTEGER NOT NULL,
    text            TEXT NOT NULL,
    -- 'done', 'waiting', 'reading', 'writing', 'stopped' or 'failed'
    state           TEXT NOT NULL,
    error           TEXT,
    -- Of a question, as JSON: where to look, and what the person was at.
    scope           TEXT,
    focus           TEXT,
    -- Of an answer, as JSON.
    sources         TEXT NOT NULL DEFAULT '[]',
    model           TEXT,
    -- Ids of meetings it is about, whether it names them as a source or not.
    about           TEXT NOT NULL DEFAULT '[]',
    UNIQUE (conversation_id, position)
);

CREATE TABLE message_changes (
    id         TEXT PRIMARY KEY,
    message_id TEXT NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
    position   INTEGER NOT NULL,
    -- 'proposed', 'applied', 'rejected' or 'undone'
    state      TEXT NOT NULL DEFAULT 'proposed',
    -- The proposed change, and what undoing it needs, as JSON.
    what       TEXT NOT NULL,
    undo       TEXT
);
CREATE INDEX message_changes_message ON message_changes(message_id, position);

-- A trigger, so that no way of deleting a meeting can forget what was said
-- about it. It looks for the id itself, so nothing has to keep a list.
CREATE TRIGGER meeting_forgotten AFTER DELETE ON meetings
BEGIN
    -- One still being written would bring back what is gone.
    UPDATE messages SET text = '', sources = '[]', about = '["' || OLD.id || '"]',
        state = iif(state IN ('waiting', 'reading', 'writing'), 'stopped', state)
    WHERE role = 'assistant' AND (
        instr(sources, '"' || OLD.id || '"') > 0
        OR instr(about, '"' || OLD.id || '"') > 0
        OR EXISTS (SELECT 1 FROM message_changes c WHERE c.message_id = messages.id
                   AND (instr(c.what, '"' || OLD.id || '"') > 0
                        OR instr(coalesce(c.undo, ''), '"' || OLD.id || '"') > 0)));
    DELETE FROM message_changes WHERE message_id IN
        (SELECT id FROM messages WHERE role = 'assistant'
         AND instr(about, '"' || OLD.id || '"') > 0);
    -- Of a question only what was selected or looked at in that meeting.
    UPDATE messages SET focus = NULL, about = '[]'
    WHERE instr(about, '"' || OLD.id || '"') > 0;
END;
