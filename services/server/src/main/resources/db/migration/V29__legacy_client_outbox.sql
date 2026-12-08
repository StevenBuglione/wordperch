CREATE TABLE legacy_client_outbox (
    id TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    origin_label TEXT NOT NULL,
    edition_sha256 TEXT NOT NULL,
    payload_sha256 TEXT NOT NULL,
    pending_notes_count INTEGER NOT NULL DEFAULT 0,
    pending_recordings_count INTEGER NOT NULL DEFAULT 0,
    has_progress INTEGER NOT NULL DEFAULT 0 CHECK (has_progress IN (0, 1)),
    payload_json TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    UNIQUE (principal_id, origin_label, payload_sha256)
);
