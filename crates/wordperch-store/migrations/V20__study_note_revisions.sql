CREATE TABLE study_note_revision (
    note_id TEXT NOT NULL REFERENCES saved_study_note(id) ON DELETE CASCADE,
    revision INTEGER NOT NULL CHECK(revision>=2),
    reflection TEXT NOT NULL,
    operation TEXT NOT NULL,
    request TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    undone_from INTEGER,
    PRIMARY KEY(note_id,revision),
    UNIQUE(note_id,operation)
);
