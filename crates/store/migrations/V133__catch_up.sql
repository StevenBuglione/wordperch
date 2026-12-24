-- What was written to bring a reader back into a book (#385): one row for each reader and edition, replaced each time.
-- href and utf16_offset are the place it was written for. 'told' holds the checked lines with only the section, start and
-- end of each passage: the words are read from the book again when they are shown. 'rules' is the version of the
-- instructions and checks it was written with.
CREATE TABLE reader_catch_up (
    principal_id TEXT NOT NULL,
    edition_id TEXT NOT NULL REFERENCES reading_edition(id) ON DELETE CASCADE,
    book_id TEXT NOT NULL,
    href TEXT NOT NULL,
    utf16_offset INTEGER NOT NULL CHECK (utf16_offset >= 0),
    rules INTEGER NOT NULL,
    model TEXT NOT NULL,
    made_at INTEGER NOT NULL,
    told TEXT NOT NULL,
    PRIMARY KEY (principal_id, edition_id)
);
CREATE INDEX reader_catch_up_book ON reader_catch_up(principal_id, book_id);
