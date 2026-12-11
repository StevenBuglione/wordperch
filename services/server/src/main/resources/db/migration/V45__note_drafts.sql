-- A note started on one device to be finished on another, such as a note spoken to the TV and finished on the phone.
-- It holds only text and its place: no audio is kept. Saving a note with the draft's id finishes it and removes it.
CREATE TABLE note_draft (
    id TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL,
    book_id TEXT NOT NULL,
    edition_id TEXT NOT NULL,
    href TEXT NOT NULL,
    start_offset INTEGER NOT NULL,
    end_offset INTEGER NOT NULL,
    quote TEXT NOT NULL,
    body TEXT NOT NULL,
    chapter INTEGER,
    from_device TEXT,
    created_at INTEGER NOT NULL
);
CREATE INDEX note_draft_reader ON note_draft(principal_id, created_at);
