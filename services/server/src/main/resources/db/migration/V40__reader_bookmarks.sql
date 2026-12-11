-- A reader's bookmarks: a place in one edition of a book, with the words it starts on so a list can show it.
CREATE TABLE reader_bookmark (
    id TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL,
    book_id TEXT NOT NULL,
    edition_id TEXT NOT NULL,
    href TEXT NOT NULL,
    utf16_offset INTEGER NOT NULL,
    excerpt TEXT NOT NULL,
    chapter INTEGER,
    created_at INTEGER NOT NULL,
    UNIQUE(principal_id, book_id, href, utf16_offset)
);
CREATE INDEX reader_bookmark_book ON reader_bookmark(principal_id, book_id, href, utf16_offset);
