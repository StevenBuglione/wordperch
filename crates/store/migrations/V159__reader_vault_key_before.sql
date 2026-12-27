-- The data keys a reader had before, when the installation key of the time couldn't open them. That happens when a
-- server is started with another key file and the reader links an account again. Once the right key file is back, what
-- was sealed under them opens again.
CREATE TABLE reader_vault_key_before (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    wrapped_key BLOB NOT NULL,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (principal_id, wrapped_key)
) STRICT, WITHOUT ROWID;
