-- A reader's own marks on a book: finished (whatever the place says), hidden from Home, or queued up next.
CREATE TABLE reader_book_mark (
    principal_id TEXT NOT NULL,
    book_id TEXT NOT NULL,
    mark TEXT NOT NULL CHECK (mark IN ('finished', 'hidden', 'next')),
    at INTEGER NOT NULL,
    PRIMARY KEY (principal_id, book_id, mark)
);
