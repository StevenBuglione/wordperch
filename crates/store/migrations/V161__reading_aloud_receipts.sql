-- What a voice service outside this server was given to read aloud, one row for each stretch of listening: which
-- reader, which book, to whom, when and how many characters. Never the text itself. A receipt goes with its reader and
-- its book.
CREATE TABLE speech_receipt (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    id TEXT NOT NULL,
    book_id TEXT NOT NULL REFERENCES library_series(id) ON DELETE CASCADE,
    speaker TEXT NOT NULL,
    name TEXT NOT NULL,
    destination TEXT NOT NULL,
    paid_by TEXT NOT NULL CHECK (paid_by IN ('nobody', 'owner', 'reader')),
    passages INTEGER NOT NULL CHECK (passages > 0),
    characters INTEGER NOT NULL CHECK (characters > 0),
    started_at INTEGER NOT NULL,
    last_at INTEGER NOT NULL,
    PRIMARY KEY (principal_id, id)
) STRICT;
CREATE INDEX speech_receipt_history ON speech_receipt(principal_id, last_at DESC);
