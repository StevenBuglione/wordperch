-- A single current quiz and a bounded summary of past attempts per reader and edition.
CREATE TABLE reader_study (
    principal_id TEXT NOT NULL,
    book_id TEXT NOT NULL,
    edition_id TEXT NOT NULL,
    revision INTEGER NOT NULL,
    state TEXT NOT NULL,
    PRIMARY KEY(principal_id, book_id)
);
