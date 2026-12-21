CREATE TABLE speech_consent (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    speaker TEXT NOT NULL,
    destination TEXT NOT NULL,
    given_at INTEGER NOT NULL,
    PRIMARY KEY(principal_id, speaker)
) STRICT;
