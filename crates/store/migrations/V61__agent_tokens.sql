-- Tokens a reader makes for their own AI agents to reach WordPerch over MCP (#109). Only a SHA-256 digest of each
-- token is kept, with its last four characters so Settings can tell tokens apart. Revoked tokens stay listed.
CREATE TABLE agent_token (
    id TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL REFERENCES library_reader(id),
    label TEXT NOT NULL,
    hint TEXT NOT NULL,
    verifier BLOB NOT NULL UNIQUE,
    allow_changes INTEGER NOT NULL DEFAULT 0 CHECK(allow_changes IN (0, 1)),
    created_at INTEGER NOT NULL,
    last_used_at INTEGER,
    revoked_at INTEGER
);
CREATE INDEX agent_token_reader ON agent_token(principal_id);

-- What an agent did with a token: every change it made, and every passage it quoted (which also counts towards the
-- token's daily passage allowance). Kept beside the token for the reader's own log.
CREATE TABLE agent_activity (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    principal_id TEXT NOT NULL REFERENCES library_reader(id),
    token_id TEXT NOT NULL REFERENCES agent_token(id),
    tool TEXT NOT NULL,
    book_id TEXT,
    summary TEXT NOT NULL,
    chars INTEGER NOT NULL DEFAULT 0,
    at INTEGER NOT NULL
);
CREATE INDEX agent_activity_token ON agent_activity(token_id, at);
