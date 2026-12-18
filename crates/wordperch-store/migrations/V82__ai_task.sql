-- The one record of AI work (#211, #212): every run that sends a reader's text, a book's text or audio to a model.
-- principal_id is the reader who started it, or NULL for the server's own background work. steps is a JSON array of
-- the steps as they happened; provider is the declared branding and account line, and sent what left the server
-- (passages, notes, destination), both as JSON. Times are epoch
-- milliseconds. book_id is not a foreign key: a task outlives a book's removal in its 30 days, as a record of what ran.
CREATE TABLE ai_task (
    id TEXT PRIMARY KEY,
    principal_id TEXT REFERENCES library_reader(id) ON DELETE CASCADE,
    kind TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('queued','running','done','stopped','failed','refused')),
    origin TEXT NOT NULL CHECK (origin IN ('reader','background','preview')),
    title TEXT NOT NULL,
    book_id TEXT,
    book_title TEXT,
    thread_id TEXT,
    provider TEXT,
    steps TEXT NOT NULL DEFAULT '[]',
    started_at INTEGER NOT NULL,
    finished_at INTEGER,
    problem TEXT,
    mode TEXT,
    sent TEXT,
    retryable INTEGER NOT NULL DEFAULT 0,
    summary TEXT
);
CREATE INDEX ai_task_reader ON ai_task(principal_id, started_at);
CREATE INDEX ai_task_open ON ai_task(status) WHERE status IN ('queued','running');
