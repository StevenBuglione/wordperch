-- The chapters a book prints (#385), worked out from its table of contents. A row holds from its place to `ends`, where
-- the next row or the next section begins. Every section has a row at 0, and `starts` is 0 there when a chapter goes on
-- from the section before. `number` is NULL where the book prints none, or none that can be trusted. `listed` is 1 in
-- what a list of chapters shows. `words` are the section's words times the row's share of its text. All of this can be
-- made again from the book, and nothing here is a reader's.
CREATE TABLE reading_chapter (
    edition_id TEXT NOT NULL REFERENCES reading_edition(id) ON DELETE CASCADE,
    href TEXT NOT NULL,
    utf16_offset INTEGER NOT NULL CHECK (utf16_offset >= 0),
    ends INTEGER NOT NULL CHECK (ends >= utf16_offset),
    number INTEGER CHECK (number > 0),
    title TEXT,
    starts INTEGER NOT NULL CHECK (starts IN (0, 1)),
    listed INTEGER NOT NULL CHECK (listed IN (0, 1)),
    words INTEGER NOT NULL CHECK (words >= 0),
    PRIMARY KEY (edition_id, href, utf16_offset)
) STRICT, WITHOUT ROWID;

-- Which table of contents was looked at, and by which version of the rule. `found` is 0 when there was none to read: it
-- isn't looked for again until the book is next opened.
CREATE TABLE reading_chapter_look (
    edition_id TEXT PRIMARY KEY NOT NULL REFERENCES reading_edition(id) ON DELETE CASCADE,
    rule INTEGER NOT NULL,
    found INTEGER NOT NULL CHECK (found IN (0, 1))
) STRICT, WITHOUT ROWID;
