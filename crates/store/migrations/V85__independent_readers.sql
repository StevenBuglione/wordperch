-- Preserve the reader key and every dependent row. A reader can now exist without
-- an upstream account. Connection and upstream IDs are either both present or absent.
PRAGMA foreign_keys = OFF;
SAVEPOINT independent_readers;

CREATE TABLE new_library_reader (
    id TEXT PRIMARY KEY,
    connection_id TEXT REFERENCES library_connection(id),
    upstream_id TEXT,
    name TEXT NOT NULL,
    key_ciphertext BLOB NOT NULL,
    active INTEGER NOT NULL CHECK (active IN (0, 1)),
    upstream_created_utc TEXT,
    key_in_vault INTEGER NOT NULL DEFAULT 0 CHECK (key_in_vault IN (0, 1)),
    CHECK ((connection_id IS NULL) = (upstream_id IS NULL)),
    CHECK (connection_id IS NOT NULL OR (upstream_created_utc IS NULL AND key_in_vault = 1)),
    UNIQUE(connection_id, upstream_id)
);
INSERT INTO new_library_reader
SELECT id, connection_id, upstream_id, name, key_ciphertext, active, upstream_created_utc, key_in_vault
FROM library_reader;
DROP TABLE library_reader;
ALTER TABLE new_library_reader RENAME TO library_reader;

CREATE TABLE reader_account (
    principal_id TEXT PRIMARY KEY NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    username TEXT NOT NULL COLLATE NOCASE UNIQUE,
    password_hash TEXT NOT NULL,
    recovery_verifier BLOB NOT NULL UNIQUE CHECK (length(recovery_verifier) = 32),
    changed_at INTEGER NOT NULL,
    legacy_sign_in INTEGER NOT NULL CHECK (legacy_sign_in IN (0, 1))
);
CREATE TABLE account_invitation (
    verifier BLOB PRIMARY KEY NOT NULL CHECK (length(verifier) = 32),
    username TEXT NOT NULL COLLATE NOCASE UNIQUE,
    existing_reader TEXT UNIQUE REFERENCES library_reader(id) ON DELETE CASCADE,
    expires_at INTEGER NOT NULL
);
-- Only sessions backed by a WordPerch identity can survive loss of a provider link.
CREATE TABLE account_session (
    verifier BLOB PRIMARY KEY NOT NULL REFERENCES reader_session(verifier) ON DELETE CASCADE
);

CREATE TEMP TABLE migration_fk_check (violations INTEGER CHECK (violations = 0));
INSERT INTO migration_fk_check SELECT count(*) FROM pragma_foreign_key_check;
DROP TABLE migration_fk_check;
RELEASE SAVEPOINT independent_readers;
PRAGMA foreign_keys = ON;
