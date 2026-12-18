-- Saved AI conversations (#211): a reader's titled threads, each in one mode, and their messages in order.
-- Threads are the reader's own data, kept until they delete them, a book's data is forgotten, or the reader is removed.
-- parts is the message's ordered JSON parts (text, OpenUI, citations, a feature's card); text is the plain words of
-- the message, for search. choice, context, provider, sent and scope are JSON. Times are epoch milliseconds.
CREATE TABLE ai_thread (
    id TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    mode TEXT NOT NULL,
    book_id TEXT,
    book_title TEXT,
    pinned INTEGER NOT NULL DEFAULT 0,
    archived INTEGER NOT NULL DEFAULT 0,
    choice TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    last_line TEXT
);
CREATE INDEX ai_thread_reader ON ai_thread(principal_id, updated_at);

CREATE TABLE ai_message (
    id TEXT PRIMARY KEY,
    thread_id TEXT NOT NULL REFERENCES ai_thread(id) ON DELETE CASCADE,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    role TEXT NOT NULL CHECK (role IN ('reader','assistant')),
    parts TEXT NOT NULL,
    text TEXT NOT NULL DEFAULT '',
    task_id TEXT,
    provider TEXT,
    sent TEXT,
    elapsed_ms INTEGER,
    scope TEXT,
    created_at INTEGER NOT NULL,
    seq INTEGER NOT NULL,
    context TEXT
);
CREATE INDEX ai_message_thread ON ai_message(thread_id, seq);

ALTER TABLE ai_task ADD COLUMN message_id TEXT;
