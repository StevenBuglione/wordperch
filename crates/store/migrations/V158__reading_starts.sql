-- The place a reader's current reading of a text began with. Every place saved in it has this revision or a later one,
-- so a place with an earlier one belongs to a reading that is over.
CREATE TABLE reading_start (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    edition_id TEXT NOT NULL REFERENCES reading_edition(id) ON DELETE CASCADE,
    revision INTEGER NOT NULL CHECK (revision > 0),
    at INTEGER NOT NULL,
    PRIMARY KEY (principal_id, edition_id)
) STRICT, WITHOUT ROWID;

-- The same for a recording.
CREATE TABLE audiobook_start (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    recording_id TEXT NOT NULL REFERENCES audiobook_recording(id) ON DELETE CASCADE,
    revision INTEGER NOT NULL CHECK (revision > 0),
    at INTEGER NOT NULL,
    PRIMARY KEY (principal_id, recording_id)
) STRICT, WITHOUT ROWID;
