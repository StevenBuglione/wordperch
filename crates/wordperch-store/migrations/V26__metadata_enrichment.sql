CREATE TABLE enrichment_curator_grant (
    principal_id TEXT PRIMARY KEY REFERENCES library_reader(id) ON DELETE CASCADE,
    granted_at INTEGER NOT NULL
);

CREATE TABLE enrichment_field_revision (
    id TEXT PRIMARY KEY,
    edition_id TEXT NOT NULL REFERENCES reading_edition(id) ON DELETE CASCADE,
    audience TEXT NOT NULL CHECK (audience IN ('private', 'shared')),
    owner_principal_id TEXT NOT NULL DEFAULT '',
    field_key TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK (revision >= 1),
    origin TEXT NOT NULL CHECK (origin IN ('source', 'generated', 'imported', 'human')),
    value_text TEXT NOT NULL,
    quote TEXT NOT NULL DEFAULT '',
    quote_href TEXT NOT NULL DEFAULT '',
    quote_start INTEGER NOT NULL DEFAULT 0,
    quote_end INTEGER NOT NULL DEFAULT 0,
    max_input_spine_index INTEGER NOT NULL DEFAULT 0,
    max_input_href TEXT NOT NULL DEFAULT '',
    max_input_end_utf16 INTEGER NOT NULL DEFAULT 0,
    language TEXT NOT NULL DEFAULT 'en',
    recipe TEXT NOT NULL DEFAULT 'chapter_summary',
    provider_profile TEXT NOT NULL DEFAULT '',
    protected INTEGER NOT NULL DEFAULT 0 CHECK (protected IN (0, 1)),
    review_state TEXT NOT NULL CHECK (review_state IN ('published', 'candidate', 'review')),
    editor_principal_id TEXT NOT NULL DEFAULT '',
    operation_id TEXT,
    request_json TEXT,
    created_at INTEGER NOT NULL,
    UNIQUE (edition_id, audience, owner_principal_id, field_key, revision)
);

CREATE INDEX enrichment_field_lookup
    ON enrichment_field_revision (edition_id, audience, owner_principal_id, field_key, revision DESC);

CREATE UNIQUE INDEX enrichment_field_operation
    ON enrichment_field_revision (edition_id, audience, owner_principal_id, field_key, operation_id)
    WHERE operation_id IS NOT NULL;

CREATE TABLE metadata_batch (
    id TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    operation_id TEXT NOT NULL,
    request_hash TEXT NOT NULL,
    recipe TEXT NOT NULL,
    language TEXT NOT NULL,
    visibility TEXT NOT NULL CHECK (visibility IN ('private', 'shared')),
    provider_profile TEXT NOT NULL,
    schedule_id TEXT,
    created_at INTEGER NOT NULL,
    UNIQUE (principal_id, operation_id)
);

CREATE TABLE metadata_job (
    id TEXT PRIMARY KEY,
    batch_id TEXT NOT NULL REFERENCES metadata_batch(id) ON DELETE CASCADE,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    series_id TEXT NOT NULL REFERENCES library_series(id) ON DELETE CASCADE,
    edition_id TEXT REFERENCES reading_edition(id) ON DELETE SET NULL,
    pinned_source_sha256 TEXT,
    recipe TEXT NOT NULL,
    language TEXT NOT NULL,
    visibility TEXT NOT NULL CHECK (visibility IN ('private', 'shared')),
    provider_profile TEXT NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('queued', 'running', 'succeeded', 'partial', 'blocked', 'failed', 'cancelled')),
    attempt INTEGER NOT NULL DEFAULT 1,
    completed_stages INTEGER NOT NULL DEFAULT 0,
    total_stages INTEGER NOT NULL DEFAULT 1,
    reason TEXT,
    fence TEXT,
    lease_until INTEGER,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE INDEX metadata_job_batch ON metadata_job (batch_id, created_at);
CREATE INDEX metadata_job_queue ON metadata_job (state, created_at);

CREATE TABLE metadata_schedule (
    id TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    etag TEXT NOT NULL,
    rule TEXT NOT NULL CHECK (rule IN ('once', 'daily', 'weekly')),
    local_time TEXT NOT NULL,
    day_of_week INTEGER CHECK (day_of_week IS NULL OR (day_of_week >= 1 AND day_of_week <= 7)),
    zone_id TEXT NOT NULL,
    recipe TEXT NOT NULL,
    language TEXT NOT NULL,
    visibility TEXT NOT NULL CHECK (visibility IN ('private', 'shared')),
    provider_profile TEXT NOT NULL,
    paused INTEGER NOT NULL DEFAULT 0 CHECK (paused IN (0, 1)),
    next_run_utc INTEGER,
    skipped_missed_count INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE metadata_schedule_item (
    schedule_id TEXT NOT NULL REFERENCES metadata_schedule(id) ON DELETE CASCADE,
    series_id TEXT NOT NULL REFERENCES library_series(id) ON DELETE CASCADE,
    edition_id TEXT REFERENCES reading_edition(id) ON DELETE SET NULL,
    pinned_source_sha256 TEXT,
    PRIMARY KEY (schedule_id, series_id)
);

CREATE TABLE metadata_schedule_occurrence (
    schedule_id TEXT NOT NULL REFERENCES metadata_schedule(id) ON DELETE CASCADE,
    scheduled_instant_utc INTEGER NOT NULL,
    batch_id TEXT NOT NULL REFERENCES metadata_batch(id) ON DELETE CASCADE,
    skipped_count INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (schedule_id, scheduled_instant_utc)
);

CREATE TABLE metadata_import_receipt (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    operation_id TEXT NOT NULL,
    bundle_sha256 TEXT NOT NULL,
    result_json TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (principal_id, operation_id)
);

CREATE TABLE metadata_unbound_import (
    id TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    source_sha256 TEXT NOT NULL,
    text_version TEXT NOT NULL,
    manifest_json TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
