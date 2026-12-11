-- News for one reader that WordPerch can't work out again later, such as the admin's reply to what they sent.
-- Each item names what it came from, and may hold back its words until the reader reaches a chapter of a book.
CREATE TABLE reader_inbox_item (
    id TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL,
    kind TEXT NOT NULL,
    title TEXT NOT NULL,
    body TEXT NOT NULL,
    source TEXT NOT NULL,
    book_id TEXT,
    spoiler_chapter INTEGER,
    created_at INTEGER NOT NULL,
    UNIQUE (principal_id, source)
);
CREATE INDEX reader_inbox_item_reader ON reader_inbox_item(principal_id, created_at);

ALTER TABLE reader_feedback ADD COLUMN reply TEXT;
ALTER TABLE reader_feedback ADD COLUMN reply_up_to INTEGER;

-- Each time a reader finished a book, kept when they start it over or unmark it, for their reading over the years.
CREATE TABLE reader_finish_event (
    principal_id TEXT NOT NULL,
    book_id TEXT NOT NULL,
    at INTEGER NOT NULL,
    source TEXT NOT NULL,
    PRIMARY KEY (principal_id, book_id, at)
);
INSERT OR IGNORE INTO reader_finish_event(principal_id, book_id, at, source)
    SELECT principal_id, book_id, at, 'mark' FROM reader_book_mark WHERE mark='finished';
