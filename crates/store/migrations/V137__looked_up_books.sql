-- Looking books up in the sources an admin turned on (#374). One source's answer about one book, kept as it came. 'found'
-- is a record about this book. 'candidate' was picked from a search and is still to be read. 'unsure' holds the few that
-- could be meant. 'no_way' says that the source has nothing to go by yet. The book is named as its library names it.
CREATE TABLE book_answer (
    connection_id TEXT NOT NULL,
    book TEXT NOT NULL,
    source TEXT NOT NULL REFERENCES source_state(source) ON DELETE CASCADE,
    outcome TEXT NOT NULL CHECK (outcome IN ('found', 'candidate', 'unsure', 'nothing', 'no_way', 'failed')),
    -- A JSON array of records.
    records TEXT NOT NULL,
    -- A person said that this record is the book.
    chosen INTEGER NOT NULL DEFAULT 0 CHECK (chosen IN (0, 1)),
    -- The numbers in the file led to nothing sure here, so the title is searched for next.
    tried INTEGER NOT NULL DEFAULT 0 CHECK (tried IN (0, 1)),
    source_version TEXT NOT NULL,
    shape INTEGER NOT NULL,
    asked_at INTEGER NOT NULL,
    again_at INTEGER NOT NULL,
    attempts INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (connection_id, book, source)
) STRICT, WITHOUT ROWID;

-- How far looking a book up has come. A person is asked once at most which outside book it is. What they searched for by
-- hand is offered under `search_id`, and doesn't count. 'left' says that a person went back to what the file says.
CREATE TABLE book_lookup (
    connection_id TEXT NOT NULL,
    book TEXT NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('looking', 'certain', 'asking', 'unknown', 'left')),
    filling INTEGER NOT NULL DEFAULT 0 CHECK (filling IN (0, 1)),
    asked INTEGER NOT NULL DEFAULT 0 CHECK (asked IN (0, 1)),
    question_id TEXT,
    question TEXT,
    search_id TEXT,
    search TEXT,
    PRIMARY KEY (connection_id, book),
    CHECK ((question_id IS NULL) = (question IS NULL)),
    CHECK ((state = 'asking') = (question IS NOT NULL)),
    CHECK ((search_id IS NULL) = (search IS NULL))
) STRICT, WITHOUT ROWID;

-- The order the sources had when the book's details were worked out, and where its record can be read.
ALTER TABLE book_record ADD COLUMN position INTEGER NOT NULL DEFAULT 0;
ALTER TABLE book_record ADD COLUMN link TEXT;
