-- The per-reader credential vault (#91). Each reader has a random data key, wrapped by the installation key; each
-- secret is sealed with that reader's key and bound to its own row. Only ciphertext is stored here, so a database
-- backup holds no secret in plaintext and can't be opened without the installation key.
CREATE TABLE reader_vault_key (
    principal_id TEXT PRIMARY KEY REFERENCES library_reader(id) ON DELETE CASCADE,
    wrapped_key BLOB NOT NULL,
    created_at INTEGER NOT NULL
);

CREATE TABLE reader_credential (
    -- The opaque handle clients and plugins use. It stays the same when the secret is replaced.
    handle TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('library', 'intelligence')),
    provider TEXT NOT NULL,
    method TEXT NOT NULL CHECK (method IN ('api_key', 'oauth', 'password_exchange', 'token')),
    label TEXT,
    ciphertext BLOB NOT NULL,
    -- 'needs_relink' once the provider refused it; the reader links it again.
    state TEXT NOT NULL DEFAULT 'linked' CHECK (state IN ('linked', 'needs_relink')),
    expires_at INTEGER,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    last_used_at INTEGER,
    UNIQUE (principal_id, kind, provider)
);

-- What happened to each credential, never its value. It outlives the credential and the reader's profile.
CREATE TABLE credential_audit (
    id INTEGER PRIMARY KEY,
    principal_id TEXT NOT NULL,
    handle TEXT NOT NULL,
    kind TEXT NOT NULL,
    provider TEXT NOT NULL,
    action TEXT NOT NULL CHECK (action IN ('linked', 'replaced', 'removed', 'needs_relink')),
    actor TEXT NOT NULL CHECK (actor IN ('reader', 'owner', 'server')),
    occurred_at INTEGER NOT NULL
);
CREATE INDEX credential_audit_by_reader ON credential_audit(principal_id, occurred_at);
