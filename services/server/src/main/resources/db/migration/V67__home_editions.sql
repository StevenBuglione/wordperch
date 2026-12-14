-- The household Home edition (#99): each day's themed rows, as data clients render. See docs/v2.0/platform/home-rows.md.
-- An edition is built from the calendar and the library's own genres and tags ('rules'), or with row titles and order
-- from the household's pinned model ('model'). Each reader's Home narrows it to the books they may open.
CREATE TABLE home_edition (
    day TEXT PRIMARY KEY,
    source TEXT NOT NULL CHECK (source IN ('rules', 'model')),
    body TEXT NOT NULL,
    created_at INTEGER NOT NULL
);

-- Books an edition put in a row, so a long season rotates rather than repeating them.
CREATE TABLE home_featured (
    book_id TEXT NOT NULL,
    day TEXT NOT NULL,
    PRIMARY KEY (book_id, day)
);

-- Theme tags the household model chose for a book from its metadata alone, from a fixed list. source_sha256 is the
-- metadata they were chosen from, so a changed book is tagged again and an unchanged one never is.
CREATE TABLE home_book_tags (
    book_id TEXT PRIMARY KEY,
    tags TEXT NOT NULL,
    source_sha256 TEXT NOT NULL,
    tagged_at INTEGER NOT NULL
);

-- Dates the owner added, such as a book club meeting, with the genre or tag words that match them.
CREATE TABLE home_date (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    starts TEXT NOT NULL,
    ends TEXT NOT NULL,
    words TEXT NOT NULL,
    created_at INTEGER NOT NULL
);

-- The owner's Home controls: the household model on or off, themes turned off, a pinned theme and a frozen edition.
CREATE TABLE home_setting (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    body TEXT NOT NULL
);
