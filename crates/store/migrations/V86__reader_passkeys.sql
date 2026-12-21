CREATE TABLE reader_passkey (
    credential_id BLOB PRIMARY KEY NOT NULL,
    principal_id TEXT NOT NULL REFERENCES reader_account(principal_id) ON DELETE CASCADE,
    origin TEXT NOT NULL,
    record TEXT NOT NULL,
    added_at INTEGER NOT NULL
);
CREATE INDEX passkey_reader ON reader_passkey(principal_id, origin);
