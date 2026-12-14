-- Several libraries at once (#186): the libraries beside the one readers sign in to, in the owner's order.
-- See docs/v2.0/platform/library-identity.md. The library readers sign in to stays in library_active_source and keeps
-- its generation; another library is a connection without a generation, so replacing the first never meets it.
PRAGMA foreign_keys = OFF;
SAVEPOINT library_members_migration;

-- 1. A generation names the library readers sign in to, and each one that replaced it. Other libraries have none.
CREATE TABLE new_library_connection (
    id TEXT PRIMARY KEY,
    generation INTEGER UNIQUE CHECK (generation IS NULL OR generation > 0),
    base_url TEXT NOT NULL,
    kavita_install_id TEXT
);
INSERT INTO new_library_connection(id, generation, base_url, kavita_install_id)
SELECT id, generation, base_url, kavita_install_id FROM library_connection;
DROP TABLE library_connection;
ALTER TABLE new_library_connection RENAME TO library_connection;

-- 2. The other libraries. A library without accounts of its own reaches readers through the owner's link, sealed
-- with the installation key, and the owner's per-reader permissions. Its IDs reach clients as "@<key>/<id>".
CREATE TABLE library_member (
    connection_id TEXT PRIMARY KEY REFERENCES library_connection(id),
    key TEXT NOT NULL UNIQUE CHECK (length(key) BETWEEN 1 AND 16 AND key NOT GLOB '*[^a-z0-9]*'),
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 80),
    provider TEXT NOT NULL,
    position INTEGER NOT NULL UNIQUE CHECK (position > 0),
    enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    owner_link BLOB NOT NULL,
    added_at INTEGER NOT NULL
);

-- 3. A database whose references would break stops here and stays at V61.
CREATE TEMP TABLE migration_fk_check (violations INTEGER CHECK (violations = 0));
INSERT INTO migration_fk_check SELECT count(*) FROM pragma_foreign_key_check;
DROP TABLE migration_fk_check;
RELEASE SAVEPOINT library_members_migration;
PRAGMA foreign_keys = ON;
