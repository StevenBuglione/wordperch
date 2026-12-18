-- Highlights and notes a reader makes while reading: anchored to a passage of their copy of a book.
CREATE TABLE reader_note (
    id TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL,
    book_id TEXT NOT NULL,
    edition_id TEXT NOT NULL,
    href TEXT NOT NULL,
    start_offset INTEGER NOT NULL,
    end_offset INTEGER NOT NULL,
    quote TEXT NOT NULL,
    body TEXT NOT NULL DEFAULT '',
    chapter INTEGER,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE INDEX reader_note_book ON reader_note(principal_id, book_id, created_at);
CREATE INDEX reader_note_recent ON reader_note(principal_id, created_at);
