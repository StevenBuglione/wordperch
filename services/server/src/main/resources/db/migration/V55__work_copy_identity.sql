-- Several libraries (#90): a book ID now names a work, and each library's item for it is a copy of that work.
-- See docs/v2.0/platform/library-identity.md. Every existing book becomes a work with one copy under the same ID, so
-- book IDs, editions, notes and places read back unchanged. Provider IDs are stored as text from here on; Kavita's
-- integers become their decimal text.
PRAGMA foreign_keys = OFF;
SAVEPOINT work_copy_migration;

-- 1. Copies: one library's item for a work.
CREATE TABLE library_copy (
    id TEXT PRIMARY KEY,
    work_id TEXT NOT NULL REFERENCES library_series(id),
    connection_id TEXT NOT NULL REFERENCES library_connection(id),
    upstream_series TEXT NOT NULL,
    upstream_chapter TEXT NOT NULL DEFAULT '0',
    -- Why the copy belongs to its work: its own (origin), a shared identifier, the same file, or a reader's answer.
    link TEXT NOT NULL CHECK (link IN ('origin', 'identifier', 'hash', 'confirmed')),
    linked_at INTEGER NOT NULL,
    -- When the library stopped listing it; the copy and the work's reading stay.
    missing_since INTEGER,
    UNIQUE(connection_id, upstream_series, upstream_chapter)
);
CREATE INDEX library_copy_work ON library_copy(work_id);

-- 2. Every book so far is its own work's only copy, under the same ID.
INSERT INTO library_copy(id, work_id, connection_id, upstream_series, upstream_chapter, link, linked_at)
SELECT id, id, connection_id, CAST(upstream_id AS TEXT), CAST(upstream_chapter AS TEXT), 'origin', CAST(strftime('%s', 'now') AS INTEGER)
FROM library_series;

-- 3. The work table keeps only the ID that reading hangs off.
CREATE TABLE new_library_series (id TEXT PRIMARY KEY);
INSERT INTO new_library_series(id) SELECT id FROM library_series;
DROP TABLE library_series;
ALTER TABLE new_library_series RENAME TO library_series;

-- 4. The catalog mirror and reader links with provider IDs as text.
CREATE TABLE new_catalog_series (
    connection_id TEXT NOT NULL REFERENCES library_connection(id),
    upstream_id TEXT NOT NULL,
    library_id TEXT NOT NULL,
    name TEXT NOT NULL,
    sort_name TEXT NOT NULL,
    added_at TEXT NOT NULL,
    changed_at TEXT NOT NULL,
    word_count INTEGER NOT NULL DEFAULT 0,
    book_count INTEGER NOT NULL DEFAULT 0,
    detail_changed_at TEXT,
    seen INTEGER NOT NULL,
    PRIMARY KEY (connection_id, upstream_id)
);
INSERT INTO new_catalog_series
SELECT connection_id, CAST(upstream_id AS TEXT), CAST(library_id AS TEXT), name, sort_name, added_at, changed_at, word_count,
    book_count, detail_changed_at, seen
FROM catalog_series;

-- A catalog row is one copy; book_id is its work, which several copies may share.
CREATE TABLE new_catalog_book (
    connection_id TEXT NOT NULL,
    upstream_series TEXT NOT NULL,
    upstream_chapter TEXT NOT NULL,
    copy_id TEXT NOT NULL UNIQUE REFERENCES library_copy(id),
    book_id TEXT NOT NULL REFERENCES library_series(id),
    position INTEGER NOT NULL,
    number REAL,
    title TEXT NOT NULL,
    sort_title TEXT NOT NULL,
    summary TEXT,
    genres TEXT NOT NULL DEFAULT '[]',
    release_year INTEGER,
    language TEXT,
    isbn TEXT,
    word_count INTEGER NOT NULL DEFAULT 0,
    pages INTEGER NOT NULL DEFAULT 0,
    age_rating INTEGER NOT NULL DEFAULT 0,
    readable INTEGER NOT NULL DEFAULT 1,
    added_at TEXT NOT NULL,
    PRIMARY KEY (connection_id, upstream_series, upstream_chapter),
    FOREIGN KEY (connection_id, upstream_series) REFERENCES catalog_series(connection_id, upstream_id) ON DELETE CASCADE
);
INSERT INTO new_catalog_book
SELECT connection_id, CAST(upstream_series AS TEXT), CAST(upstream_chapter AS TEXT), book_id, book_id, position, number, title,
    sort_title, summary, genres, release_year, language, isbn, word_count, pages, age_rating, readable, added_at
FROM catalog_book;

CREATE TABLE new_catalog_writer (
    connection_id TEXT NOT NULL,
    upstream_series TEXT NOT NULL,
    upstream_chapter TEXT NOT NULL,
    person_id TEXT NOT NULL,
    name TEXT NOT NULL,
    position INTEGER NOT NULL,
    PRIMARY KEY (connection_id, upstream_series, upstream_chapter, person_id),
    FOREIGN KEY (connection_id, upstream_series, upstream_chapter)
        REFERENCES catalog_book(connection_id, upstream_series, upstream_chapter) ON DELETE CASCADE
);
INSERT INTO new_catalog_writer
SELECT connection_id, CAST(upstream_series AS TEXT), CAST(upstream_chapter AS TEXT), CAST(person_id AS TEXT), name, position
FROM catalog_writer;

CREATE TABLE new_catalog_progress (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    connection_id TEXT NOT NULL,
    upstream_series TEXT NOT NULL,
    upstream_chapter TEXT NOT NULL,
    pages_read INTEGER NOT NULL,
    last_read_at TEXT,
    PRIMARY KEY (principal_id, connection_id, upstream_series, upstream_chapter)
);
INSERT INTO new_catalog_progress
SELECT principal_id, connection_id, CAST(upstream_series AS TEXT), CAST(upstream_chapter AS TEXT), pages_read, last_read_at
FROM catalog_progress;

CREATE TABLE new_library_reader (
    id TEXT PRIMARY KEY,
    connection_id TEXT NOT NULL REFERENCES library_connection(id),
    upstream_id TEXT NOT NULL,
    name TEXT NOT NULL,
    key_ciphertext BLOB NOT NULL,
    active INTEGER NOT NULL CHECK (active IN (0, 1)),
    upstream_created_utc TEXT,
    UNIQUE(connection_id, upstream_id)
);
INSERT INTO new_library_reader
SELECT id, connection_id, CAST(upstream_id AS TEXT), name, key_ciphertext, active, upstream_created_utc
FROM library_reader;

DROP TABLE catalog_writer;
DROP TABLE catalog_book;
DROP TABLE catalog_series;
DROP TABLE catalog_progress;
DROP TABLE library_reader;
ALTER TABLE new_catalog_series RENAME TO catalog_series;
ALTER TABLE new_catalog_book RENAME TO catalog_book;
ALTER TABLE new_catalog_writer RENAME TO catalog_writer;
ALTER TABLE new_catalog_progress RENAME TO catalog_progress;
ALTER TABLE new_library_reader RENAME TO library_reader;
CREATE INDEX catalog_series_library ON catalog_series(connection_id, library_id);
CREATE INDEX catalog_book_work ON catalog_book(book_id);
CREATE INDEX catalog_book_added ON catalog_book(connection_id, added_at);
CREATE INDEX catalog_book_title ON catalog_book(connection_id, sort_title);
CREATE INDEX catalog_writer_person ON catalog_writer(connection_id, person_id);

-- 5. Readers' answers about whether two works are one book, and the IDs of works merged into others.
CREATE TABLE work_link_decision (
    work_a TEXT NOT NULL REFERENCES library_series(id) ON DELETE CASCADE,
    work_b TEXT NOT NULL REFERENCES library_series(id) ON DELETE CASCADE,
    decision TEXT NOT NULL CHECK (decision IN ('same', 'different')),
    decided_by TEXT REFERENCES library_reader(id) ON DELETE SET NULL,
    decided_at INTEGER NOT NULL,
    PRIMARY KEY (work_a, work_b),
    CHECK (work_a < work_b)
);
CREATE TABLE work_alias (
    alias TEXT PRIMARY KEY,
    work_id TEXT NOT NULL REFERENCES library_series(id) ON DELETE CASCADE
);

-- 6. A database whose references would break stops here and stays at V54.
CREATE TEMP TABLE migration_fk_check (violations INTEGER CHECK (violations = 0));
INSERT INTO migration_fk_check SELECT count(*) FROM pragma_foreign_key_check;
DROP TABLE migration_fk_check;
RELEASE SAVEPOINT work_copy_migration;
PRAGMA foreign_keys = ON;
