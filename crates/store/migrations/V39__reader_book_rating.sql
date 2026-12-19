-- How a reader felt about a book they finished. Only they see it.
CREATE TABLE reader_book_rating (
    principal_id TEXT NOT NULL,
    book_id TEXT NOT NULL,
    rating TEXT NOT NULL CHECK (rating IN ('loved', 'liked', 'not')),
    at INTEGER NOT NULL,
    PRIMARY KEY (principal_id, book_id)
);
