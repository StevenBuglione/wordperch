CREATE TABLE folder_source (
    connection_id TEXT PRIMARY KEY NOT NULL REFERENCES library_member(connection_id) ON DELETE CASCADE,
    directory TEXT NOT NULL UNIQUE,
    writable INTEGER NOT NULL CHECK (writable IN (0,1)),
    device TEXT NOT NULL,
    scanned_at INTEGER,
    failure TEXT
);

CREATE TABLE folder_entry (
    id TEXT PRIMARY KEY NOT NULL,
    connection_id TEXT NOT NULL REFERENCES folder_source(connection_id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    stamp TEXT NOT NULL,
    digest TEXT NOT NULL,
    metadata TEXT NOT NULL,
    correction TEXT,
    added_at INTEGER NOT NULL,
    changed_at INTEGER NOT NULL,
    missing_since INTEGER
);
CREATE UNIQUE INDEX folder_live_path ON folder_entry(connection_id,path) WHERE missing_since IS NULL;
CREATE INDEX folder_digest ON folder_entry(connection_id,digest);

CREATE TABLE folder_pending (
    connection_id TEXT NOT NULL REFERENCES folder_source(connection_id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    stamp TEXT NOT NULL,
    failure TEXT,
    PRIMARY KEY(connection_id,path)
);
