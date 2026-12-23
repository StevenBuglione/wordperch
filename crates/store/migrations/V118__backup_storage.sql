-- Encrypted copies of the server's backups, kept in the owner's S3 storage (#326). secret, set_key, new_set_key and
-- new_end are sealed with the server's key. A set is the folder of copies one recovery key opens. The recovery key
-- itself is never kept: new_* is a set whose key the owner has been shown but hasn't said is saved, and new_end is the
-- end of that key, asked for to confirm. Nothing is copied until set_id is there. Both tables are emptied in every
-- backup as it is made, so a restore never brings back a key to the storage.
CREATE TABLE backup_storage (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    address TEXT NOT NULL,
    bucket TEXT NOT NULL,
    region TEXT NOT NULL,
    key_id TEXT NOT NULL,
    secret BLOB NOT NULL,
    set_id TEXT,
    set_key BLOB,
    new_set_id TEXT,
    new_set_key BLOB,
    new_end BLOB,
    -- The number given to the newest try. It only grows, over every set.
    number INTEGER NOT NULL DEFAULT 0 CHECK (number >= 0),
    -- The last copy that was sent, read back and checked. name is the backup it was made from.
    sent_number INTEGER,
    copy_id TEXT,
    name TEXT,
    made_at INTEGER,
    sent_at INTEGER,
    bytes INTEGER,
    -- When the last copy was found to be missing from the storage.
    gone_at INTEGER,
    -- Why copying doesn't work now, since when, and when it was last tried.
    failure TEXT,
    failed_since INTEGER,
    tried_at INTEGER,
    CHECK ((set_id IS NULL) = (set_key IS NULL)),
    CHECK ((new_set_id IS NULL) = (new_set_key IS NULL) AND (new_set_id IS NULL) = (new_end IS NULL)),
    CHECK ((copy_id IS NULL) = (name IS NULL) AND (copy_id IS NULL) = (made_at IS NULL)
        AND (copy_id IS NULL) = (sent_at IS NULL) AND (copy_id IS NULL) = (bytes IS NULL)
        AND (copy_id IS NULL) = (sent_number IS NULL)),
    CHECK ((failure IS NULL) = (failed_since IS NULL))
);

-- Sets from before a new recovery key. Their keys only prove which old files are this server's, so that they can be
-- removed once the new set has good copies.
CREATE TABLE backup_storage_former (
    set_id TEXT PRIMARY KEY,
    set_key BLOB NOT NULL,
    since INTEGER NOT NULL
) WITHOUT ROWID;
