CREATE TABLE reading_evidence_writer (
    principal_id TEXT PRIMARY KEY REFERENCES library_reader(id),
    edition_id TEXT NOT NULL,
    href TEXT NOT NULL,
    epoch TEXT NOT NULL UNIQUE,
    server_epoch TEXT NOT NULL,
    session_verifier BLOB NOT NULL,
    checkpoint_revision INTEGER NOT NULL,
    next_offset INTEGER NOT NULL,
    sequence INTEGER NOT NULL DEFAULT 0,
    last_end INTEGER NOT NULL,
    last_batch TEXT,
    last_recorded_ms INTEGER NOT NULL,
    expires_ms INTEGER NOT NULL,
    FOREIGN KEY(edition_id, href) REFERENCES reading_resource(edition_id, href)
);

CREATE TABLE confirmed_reading_range (
    principal_id TEXT NOT NULL REFERENCES library_reader(id),
    edition_id TEXT NOT NULL,
    href TEXT NOT NULL,
    start_utf16 INTEGER NOT NULL CHECK (start_utf16 >= 0),
    end_utf16 INTEGER NOT NULL CHECK (end_utf16 > start_utf16),
    PRIMARY KEY(principal_id, edition_id, href, start_utf16),
    FOREIGN KEY(edition_id, href) REFERENCES reading_resource(edition_id, href)
);
