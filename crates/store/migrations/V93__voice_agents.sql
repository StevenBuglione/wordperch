CREATE TABLE voice_consent (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    agent TEXT NOT NULL,
    destination TEXT NOT NULL,
    given_at INTEGER NOT NULL,
    PRIMARY KEY(principal_id, agent)
) STRICT;

CREATE TABLE voice_choice (
    principal_id TEXT PRIMARY KEY REFERENCES library_reader(id) ON DELETE CASCADE,
    agent TEXT NOT NULL,
    voice TEXT,
    chosen_at INTEGER NOT NULL
) STRICT;
