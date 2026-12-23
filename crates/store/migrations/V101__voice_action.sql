-- What a voice action saved, so a lost answer can be checked and the save undone. No spoken words, audio or quote.
CREATE TABLE voice_action (
    id TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    book_id TEXT NOT NULL REFERENCES library_series(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('note', 'bookmark')),
    target_id TEXT NOT NULL,
    made INTEGER NOT NULL CHECK (made IN (0, 1)),
    undone_at INTEGER,
    saved_at INTEGER NOT NULL,
    undo_until INTEGER NOT NULL
) STRICT;
CREATE INDEX voice_action_reader ON voice_action(principal_id, saved_at);
