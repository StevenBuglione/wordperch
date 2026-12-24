-- Where a reader is in their library's own reader, to the paragraph when it says so (#387). It belongs to the page in
-- the same row, so a new page clears it.
ALTER TABLE catalog_progress ADD COLUMN anchor TEXT;

-- The library's own ID for the only book of a series, whose upstream_chapter is '0'. The reader's place is asked for
-- with it. Empty until the series is next synced or the book is next opened.
ALTER TABLE catalog_book ADD COLUMN only_chapter TEXT;

-- Where each page of a PDF begins in its text, counted from 0, so a page in the library is the same page here. An
-- edition prepared before this gets its pages the next time it is opened.
CREATE TABLE reading_page (
    edition_id TEXT NOT NULL REFERENCES reading_edition(id) ON DELETE CASCADE,
    page INTEGER NOT NULL CHECK (page >= 0),
    href TEXT NOT NULL,
    utf16_offset INTEGER NOT NULL CHECK (utf16_offset >= 0),
    PRIMARY KEY (edition_id, page)
) STRICT, WITHOUT ROWID;

-- The other IDs of a merged book, found for every book on Home.
CREATE INDEX work_alias_work ON work_alias(work_id);
