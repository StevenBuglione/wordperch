-- What is known about a book's writer beyond the name (#372): one row for each field and each place it came from, so that
-- removing one place lets the next take over. An admin's own row comes first, then the reader's library, then each source.
-- 'value' is something to show, 'nothing' says that this place was asked and had nothing usable, and 'removed' is an
-- admin's decision to show nothing at all.
CREATE TABLE person_detail (
    connection_id TEXT NOT NULL REFERENCES library_connection(id) ON DELETE CASCADE,
    person_id TEXT NOT NULL,
    field TEXT NOT NULL CHECK (field IN ('biography', 'portrait', 'years', 'sort_name')),
    origin TEXT NOT NULL CHECK (origin IN ('admin', 'library') OR origin GLOB 'source:?*'),
    outcome TEXT NOT NULL CHECK (outcome IN ('value', 'nothing', 'removed')),
    text TEXT,
    language TEXT,
    version TEXT,
    width INTEGER,
    height INTEGER,
    born INTEGER,
    died INTEGER,
    source_name TEXT,
    link TEXT,
    licence TEXT,
    licence_link TEXT,
    creator TEXT,
    checked_at INTEGER NOT NULL,
    PRIMARY KEY (connection_id, person_id, field, origin),
    CHECK (outcome <> 'removed' OR origin = 'admin'),
    CHECK (outcome <> 'value' OR CASE field
        WHEN 'biography' THEN text IS NOT NULL
        WHEN 'sort_name' THEN text IS NOT NULL
        WHEN 'portrait' THEN version IS NOT NULL AND width IS NOT NULL AND height IS NOT NULL
        ELSE born IS NOT NULL OR died IS NOT NULL END)
) STRICT, WITHOUT ROWID;
CREATE INDEX person_detail_version ON person_detail(version) WHERE version IS NOT NULL;

-- A portrait an admin chose. It exists nowhere else, so it is kept here, where a backup holds it. Every other portrait is a
-- file that can be fetched again.
CREATE TABLE person_portrait (
    version TEXT PRIMARY KEY NOT NULL,
    small BLOB NOT NULL,
    large BLOB NOT NULL
) STRICT, WITHOUT ROWID;

-- A series' own description, read with its number of volumes. Every series is asked once more so that it is filled in.
ALTER TABLE catalog_series ADD COLUMN summary TEXT;
UPDATE catalog_series SET total_checked_at = NULL;
