CREATE TABLE library_connection (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    id TEXT NOT NULL UNIQUE,
    base_url TEXT NOT NULL
);

CREATE TABLE library_reader (
    id TEXT PRIMARY KEY,
    connection_id TEXT NOT NULL REFERENCES library_connection(id),
    upstream_id INTEGER NOT NULL,
    name TEXT NOT NULL,
    key_ciphertext BLOB NOT NULL,
    active INTEGER NOT NULL CHECK (active IN (0, 1)),
    UNIQUE(connection_id, upstream_id)
);

CREATE TABLE reader_session (
    verifier BLOB PRIMARY KEY,
    reader_id TEXT NOT NULL REFERENCES library_reader(id),
    expiry INTEGER NOT NULL
);
CREATE INDEX reader_session_by_reader ON reader_session(reader_id);

CREATE TABLE library_series (
    id TEXT PRIMARY KEY,
    connection_id TEXT NOT NULL REFERENCES library_connection(id),
    upstream_id INTEGER NOT NULL,
    UNIQUE(connection_id, upstream_id)
);
