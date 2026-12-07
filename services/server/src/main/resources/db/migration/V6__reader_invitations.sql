CREATE TABLE reader_invitation (
    token_verifier BLOB PRIMARY KEY NOT NULL CHECK (length(token_verifier) = 32),
    connection_id TEXT NOT NULL REFERENCES library_connection(id),
    upstream_name TEXT NOT NULL,
    expires_at INTEGER NOT NULL,
    UNIQUE (connection_id, upstream_name)
);
