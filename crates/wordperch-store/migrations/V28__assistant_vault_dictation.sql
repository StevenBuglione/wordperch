CREATE TABLE assistant_turn (
    id TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    edition_id TEXT REFERENCES reading_edition(id) ON DELETE SET NULL,
    href TEXT NOT NULL DEFAULT '',
    utf16_offset INTEGER NOT NULL DEFAULT 0,
    screen_revision INTEGER NOT NULL DEFAULT 0,
    target_display_id TEXT REFERENCES display_device(id) ON DELETE SET NULL,
    assistant_name TEXT NOT NULL DEFAULT 'Jeff',
    query_text TEXT NOT NULL,
    intent TEXT NOT NULL,
    pending_options_json TEXT,
    pending_expires_at INTEGER,
    temporary_chapter_href TEXT,
    response_json TEXT NOT NULL,
    operation_id TEXT,
    created_at INTEGER NOT NULL
);

CREATE UNIQUE INDEX assistant_turn_operation
    ON assistant_turn (principal_id, operation_id)
    WHERE operation_id IS NOT NULL;

CREATE TABLE display_presentation (
    display_id TEXT PRIMARY KEY REFERENCES display_device(id) ON DELETE CASCADE,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    edition_id TEXT REFERENCES reading_edition(id) ON DELETE SET NULL,
    revision INTEGER NOT NULL DEFAULT 1,
    component_kind TEXT NOT NULL CHECK (component_kind IN ('passage', 'note', 'draft', 'recap')),
    title TEXT NOT NULL,
    quote TEXT NOT NULL DEFAULT '',
    href TEXT NOT NULL DEFAULT '',
    start_utf16 INTEGER NOT NULL DEFAULT 0,
    end_utf16 INTEGER NOT NULL DEFAULT 0,
    draft_text TEXT NOT NULL DEFAULT '',
    note_id TEXT REFERENCES saved_study_note(id) ON DELETE SET NULL,
    note_revision INTEGER,
    ack_revision INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL
);

CREATE TABLE vault_sync_file (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    note_id TEXT NOT NULL REFERENCES saved_study_note(id) ON DELETE CASCADE,
    relative_path TEXT NOT NULL,
    base_revision INTEGER NOT NULL,
    last_sha256 TEXT NOT NULL,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (principal_id, note_id)
);

CREATE TABLE vault_sync_conflict (
    id TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    note_id TEXT NOT NULL REFERENCES saved_study_note(id) ON DELETE CASCADE,
    conflict_path TEXT NOT NULL,
    reason TEXT NOT NULL,
    base_revision INTEGER NOT NULL,
    server_revision INTEGER NOT NULL,
    local_content TEXT NOT NULL,
    local_sha256 TEXT NOT NULL,
    resolved INTEGER NOT NULL DEFAULT 0 CHECK (resolved IN (0, 1)),
    created_at INTEGER NOT NULL
);

CREATE VIRTUAL TABLE note_search_fts USING fts5(
    note_id UNINDEXED,
    principal_id UNINDEXED,
    edition_id UNINDEXED,
    href UNINDEXED,
    question,
    quote,
    reflection
);

CREATE TABLE dictation_intake (
    id TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    edition_id TEXT NOT NULL REFERENCES reading_edition(id) ON DELETE CASCADE,
    href TEXT NOT NULL,
    utf16_offset INTEGER NOT NULL,
    operation_id TEXT NOT NULL,
    audio_sha256 TEXT NOT NULL,
    audio_bytes INTEGER NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('staged', 'committed', 'failed', 'expired')),
    transcript TEXT,
    note_id TEXT REFERENCES saved_study_note(id) ON DELETE SET NULL,
    staging_path TEXT,
    staging_expires_at INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    completed_at INTEGER,
    UNIQUE (principal_id, operation_id)
);

CREATE TABLE audio_ticket (
    id TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    device_id TEXT NOT NULL REFERENCES display_device(id) ON DELETE CASCADE,
    turn_id TEXT NOT NULL REFERENCES assistant_turn(id) ON DELETE CASCADE,
    media_sha256 TEXT NOT NULL,
    expires_at INTEGER NOT NULL,
    consumed INTEGER NOT NULL DEFAULT 0 CHECK (consumed IN (0, 1)),
    created_at INTEGER NOT NULL
);
