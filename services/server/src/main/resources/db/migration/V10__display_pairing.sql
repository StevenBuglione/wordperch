CREATE TABLE display_pairing (
    id TEXT PRIMARY KEY,
    code_digest BLOB NOT NULL UNIQUE,
    proof_digest BLOB NOT NULL,
    name TEXT NOT NULL,
    expires_at INTEGER NOT NULL,
    principal_id TEXT REFERENCES library_reader(id)
);

CREATE TABLE display_device (
    id TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL REFERENCES library_reader(id),
    name TEXT NOT NULL,
    verifier BLOB NOT NULL UNIQUE,
    expires_at INTEGER NOT NULL
);
CREATE INDEX display_device_by_reader ON display_device(principal_id);
