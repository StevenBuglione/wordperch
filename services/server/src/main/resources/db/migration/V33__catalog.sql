-- One WordPerch book per Kavita book. Kavita keeps a series' books as chapters of one series; a book row now names
-- the chapter too. Chapter 0 means "the series' only book", which keeps every existing book ID and its reading.
PRAGMA foreign_keys = OFF;
SAVEPOINT catalog_migration;

CREATE TABLE new_library_series (
    id TEXT PRIMARY KEY,
    connection_id TEXT NOT NULL REFERENCES library_connection(id),
    upstream_id INTEGER NOT NULL,
    upstream_chapter INTEGER NOT NULL DEFAULT 0 CHECK (upstream_chapter >= 0),
    UNIQUE(connection_id, upstream_id, upstream_chapter)
);
INSERT INTO new_library_series(id, connection_id, upstream_id, upstream_chapter)
SELECT id, connection_id, upstream_id, 0 FROM library_series;
DROP TABLE library_series;
ALTER TABLE new_library_series RENAME TO library_series;

-- The per-entry file choice is replaced by real books.
DROP TABLE reading_file_choice;

-- The reader's libraries as Kavita lists them, kept so lists and search answer from here rather than one call per book.
CREATE TABLE catalog_series (
    connection_id TEXT NOT NULL REFERENCES library_connection(id),
    upstream_id INTEGER NOT NULL,
    library_id INTEGER NOT NULL,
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
CREATE INDEX catalog_series_library ON catalog_series(connection_id, library_id);

CREATE TABLE catalog_book (
    connection_id TEXT NOT NULL,
    upstream_series INTEGER NOT NULL,
    upstream_chapter INTEGER NOT NULL,
    book_id TEXT NOT NULL UNIQUE REFERENCES library_series(id),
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
CREATE INDEX catalog_book_added ON catalog_book(connection_id, added_at);
CREATE INDEX catalog_book_title ON catalog_book(connection_id, sort_title);

CREATE TABLE catalog_writer (
    connection_id TEXT NOT NULL,
    upstream_series INTEGER NOT NULL,
    upstream_chapter INTEGER NOT NULL,
    person_id INTEGER NOT NULL,
    name TEXT NOT NULL,
    position INTEGER NOT NULL,
    PRIMARY KEY (connection_id, upstream_series, upstream_chapter, person_id),
    FOREIGN KEY (connection_id, upstream_series, upstream_chapter)
        REFERENCES catalog_book(connection_id, upstream_series, upstream_chapter) ON DELETE CASCADE
);
CREATE INDEX catalog_writer_person ON catalog_writer(connection_id, person_id);

-- Each reader's own progress in Kavita's reader, so books finished there count as finished here.
CREATE TABLE catalog_progress (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    connection_id TEXT NOT NULL,
    upstream_series INTEGER NOT NULL,
    upstream_chapter INTEGER NOT NULL,
    pages_read INTEGER NOT NULL,
    last_read_at TEXT,
    PRIMARY KEY (principal_id, connection_id, upstream_series, upstream_chapter)
);

-- When each reader's view of the catalog was last brought up to date, and how far a running sync has got.
CREATE TABLE catalog_sync (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    connection_id TEXT NOT NULL,
    started_at INTEGER NOT NULL,
    finished_at INTEGER,
    series_total INTEGER NOT NULL DEFAULT 0,
    series_done INTEGER NOT NULL DEFAULT 0,
    failure TEXT,
    PRIMARY KEY (principal_id, connection_id)
);

CREATE TEMP TABLE migration_fk_check (violations INTEGER CHECK (violations = 0));
INSERT INTO migration_fk_check SELECT count(*) FROM pragma_foreign_key_check;
DROP TABLE migration_fk_check;
RELEASE SAVEPOINT catalog_migration;
PRAGMA foreign_keys = ON;
