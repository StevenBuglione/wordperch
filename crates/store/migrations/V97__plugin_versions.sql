-- The version a plugin had before its last update (#316). Its package waits in the plugins folder's .previous folder, and
-- this row holds what the owner had allowed it and where it came from, so Go back returns to exactly that.
CREATE TABLE plugin_previous (
    plugin_id TEXT PRIMARY KEY,
    version TEXT NOT NULL,
    sha256 TEXT NOT NULL,
    granted_json TEXT NOT NULL,
    reviewed_sha256 TEXT,
    origin_json TEXT,
    kept_at INTEGER NOT NULL
) STRICT;

-- What the owner decided about one version of a plugin or AI program: went back from it, so it never installs itself
-- again, or put it off with Not now.
CREATE TABLE plugin_version_choice (
    kind TEXT NOT NULL CHECK (kind IN ('plugin', 'program')),
    subject_id TEXT NOT NULL,
    version TEXT NOT NULL,
    choice TEXT NOT NULL CHECK (choice IN ('rejected', 'later')),
    decided_at INTEGER NOT NULL,
    PRIMARY KEY (kind, subject_id, version)
) STRICT;

-- Recent updates, for the Updates page.
CREATE TABLE plugin_change (
    id INTEGER PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN ('plugin', 'program')),
    subject_id TEXT NOT NULL,
    name TEXT NOT NULL,
    from_version TEXT,
    to_version TEXT NOT NULL,
    how TEXT NOT NULL CHECK (how IN ('owner', 'automatic', 'went_back')),
    changed_at INTEGER NOT NULL
) STRICT;

-- An AI plugin's install from Get until its program is ready to sign in to. It outlives a restart, so a stopped install
-- can say why and start again, and the owner who asked hears when it is ready.
CREATE TABLE plugin_setup (
    plugin_id TEXT PRIMARY KEY,
    program TEXT NOT NULL,
    asked_by TEXT REFERENCES library_reader(id) ON DELETE SET NULL,
    state TEXT NOT NULL CHECK (state IN ('running', 'stopped', 'ready')),
    problem TEXT,
    updated_at INTEGER NOT NULL
) STRICT;
