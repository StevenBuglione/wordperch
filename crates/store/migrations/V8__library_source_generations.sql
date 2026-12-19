PRAGMA foreign_keys = OFF;
SAVEPOINT library_source_migration;

CREATE TABLE new_library_connection (
    id TEXT PRIMARY KEY,
    generation INTEGER NOT NULL UNIQUE CHECK (generation > 0),
    base_url TEXT NOT NULL,
    kavita_install_id TEXT
);
INSERT INTO new_library_connection(id, generation, base_url)
SELECT id, 1, base_url FROM library_connection;
DROP TABLE library_connection;
ALTER TABLE new_library_connection RENAME TO library_connection;

CREATE TABLE library_active_source (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    connection_id TEXT NOT NULL REFERENCES library_connection(id)
);
INSERT INTO library_active_source SELECT 1, id FROM library_connection;

CREATE TABLE library_replacement_review (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    id TEXT NOT NULL UNIQUE,
    owner_session BLOB NOT NULL,
    previous_source TEXT NOT NULL REFERENCES library_connection(id),
    origin TEXT NOT NULL,
    kavita_install_id TEXT NOT NULL,
    expires_at INTEGER NOT NULL,
    activated_source TEXT REFERENCES library_connection(id)
);

CREATE TEMP TABLE migration_fk_check (violations INTEGER CHECK (violations = 0));
INSERT INTO migration_fk_check SELECT count(*) FROM pragma_foreign_key_check;
DROP TABLE migration_fk_check;
RELEASE SAVEPOINT library_source_migration;
PRAGMA foreign_keys = ON;
