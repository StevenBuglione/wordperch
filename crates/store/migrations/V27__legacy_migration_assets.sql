CREATE TABLE legacy_markdown_note (
    id TEXT PRIMARY KEY,
    archive_sha256 TEXT NOT NULL,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    legacy_note_id TEXT NOT NULL,
    vault_path TEXT NOT NULL,
    content_sha256 TEXT NOT NULL,
    content_markdown TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('imported', 'conflict_quarantined')),
    created_at INTEGER NOT NULL,
    UNIQUE (archive_sha256, vault_path)
);

CREATE TABLE legacy_board (
    id TEXT PRIMARY KEY,
    archive_sha256 TEXT NOT NULL,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    source_board_id TEXT NOT NULL,
    scene_json TEXT NOT NULL,
    media_type TEXT,
    asset_sha256 TEXT,
    created_at INTEGER NOT NULL,
    UNIQUE (archive_sha256, source_board_id)
);

CREATE TABLE legacy_recording (
    id TEXT PRIMARY KEY,
    archive_sha256 TEXT NOT NULL,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    source_recording_id TEXT NOT NULL,
    meta_json TEXT NOT NULL,
    status TEXT NOT NULL,
    pcm_sha256 TEXT,
    pcm_bytes INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    UNIQUE (archive_sha256, source_recording_id)
);
