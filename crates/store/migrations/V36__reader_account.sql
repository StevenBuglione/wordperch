-- A reader's own settings, questions and messages to the admin: what Settings shows on every device.

-- Settings that follow the reader to every device (notifications, quiet hours, Ask history length, reading habits).
CREATE TABLE reader_preference (
    principal_id TEXT NOT NULL,
    name TEXT NOT NULL,
    value TEXT NOT NULL,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (principal_id, name)
);

-- What the reader asked about a book, and how far the answer was allowed to read. Answers are not kept.
CREATE TABLE ask_history (
    id TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL,
    book_id TEXT NOT NULL,
    question TEXT NOT NULL,
    up_to INTEGER,
    created_at INTEGER NOT NULL
);
CREATE INDEX ask_history_reader ON ask_history(principal_id, created_at);

-- Ideas, problems and book reports a reader sends to their server's admin. Nothing leaves the server.
CREATE TABLE reader_feedback (
    id TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL,
    reader_name TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('idea', 'problem', 'book')),
    book_id TEXT,
    body TEXT NOT NULL,
    diagnostics TEXT,
    state TEXT NOT NULL DEFAULT 'new' CHECK (state IN ('new', 'read', 'done')),
    created_at INTEGER NOT NULL
);
CREATE INDEX reader_feedback_new ON reader_feedback(state, created_at);
