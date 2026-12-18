-- API keys for scripts (#149). The AI agents' MCP tokens (#109) become one kind of key in the same table, unchanged:
-- same IDs, digests, labels and switches, and the agents' activity stays with them. A script key belongs to a reader
-- or, with no reader, to the server's owner. It carries scopes, optionally a list of libraries and an expiry, and
-- every use is logged. See docs/v2.0/platform/api-keys.md.
PRAGMA foreign_keys = OFF;
SAVEPOINT api_keys_migration;

-- 1. The table takes its new name first, so agent_activity's reference follows it.
ALTER TABLE agent_token RENAME TO api_key;

-- 2. Then it gains the key's kind, scopes, libraries and expiry, and the owner's keys have no reader.
CREATE TABLE new_api_key (
    id TEXT PRIMARY KEY,
    -- The reader the key acts as; NULL for the owner's own keys.
    principal_id TEXT REFERENCES library_reader(id),
    -- 'agent': an AI agent's MCP token (wpa_…); 'script': a script's API key (wpk_…).
    kind TEXT NOT NULL DEFAULT 'agent' CHECK (kind IN ('agent', 'script')),
    label TEXT NOT NULL,
    hint TEXT NOT NULL,
    verifier BLOB NOT NULL UNIQUE,
    allow_changes INTEGER NOT NULL DEFAULT 0 CHECK (allow_changes IN (0, 1)),
    -- A script key's scopes, space separated; an agent's token has none and is governed by allow_changes.
    scopes TEXT NOT NULL DEFAULT '',
    -- A JSON array of library IDs as the API writes them; NULL for every library the reader may see.
    libraries TEXT,
    created_at INTEGER NOT NULL,
    expires_at INTEGER,
    last_used_at INTEGER,
    revoked_at INTEGER,
    CHECK (kind = 'script' OR principal_id IS NOT NULL)
);
INSERT INTO new_api_key(id, principal_id, kind, label, hint, verifier, allow_changes, created_at, last_used_at, revoked_at)
SELECT id, principal_id, 'agent', label, hint, verifier, allow_changes, created_at, last_used_at, revoked_at FROM api_key;
DROP TABLE api_key;
ALTER TABLE new_api_key RENAME TO api_key;
CREATE INDEX api_key_reader ON api_key(principal_id);

-- 3. Every request a script key makes: what it asked for and how the server answered. Readers and the owner see it
-- beside the key; it is kept for 90 days.
CREATE TABLE api_key_use (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    key_id TEXT NOT NULL REFERENCES api_key(id),
    principal_id TEXT REFERENCES library_reader(id),
    method TEXT NOT NULL,
    path TEXT NOT NULL,
    status INTEGER NOT NULL,
    at INTEGER NOT NULL
);
CREATE INDEX api_key_use_key ON api_key_use(key_id, at);

-- 4. A database whose references would break stops here and stays at V72.
CREATE TEMP TABLE migration_fk_check (violations INTEGER CHECK (violations = 0));
INSERT INTO migration_fk_check SELECT count(*) FROM pragma_foreign_key_check;
DROP TABLE migration_fk_check;
RELEASE SAVEPOINT api_keys_migration;
PRAGMA foreign_keys = ON;
