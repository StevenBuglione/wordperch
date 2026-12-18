CREATE TABLE reading_edition (
    id TEXT PRIMARY KEY,
    series_id TEXT NOT NULL REFERENCES library_series(id),
    source_sha256 TEXT NOT NULL,
    text_version TEXT NOT NULL,
    UNIQUE(series_id, source_sha256, text_version)
);
