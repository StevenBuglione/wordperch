-- Reading while the library is down (#93).
-- offline_access: the books each reader may still open while their library can't be reached. Every check the library
-- answers renews a row; a refusal it gives removes it. Rows older than the grace period are ignored.
CREATE TABLE offline_access (
    principal_id TEXT NOT NULL REFERENCES library_reader(id),
    work_id TEXT NOT NULL,
    title TEXT NOT NULL,
    confirmed_at INTEGER NOT NULL,
    PRIMARY KEY (principal_id, work_id)
);

-- offline_original: each prepared original by when it was last read, for the owner's size cap. An evicted original's
-- file is gone and is fetched from the library again when a reader next opens the book; backups skip it.
CREATE TABLE offline_original (
    sha256 TEXT PRIMARY KEY,
    bytes INTEGER NOT NULL,
    last_read_at INTEGER NOT NULL,
    evicted_at INTEGER
);
CREATE INDEX offline_original_read ON offline_original(evicted_at, last_read_at);
