-- Where a book that people added was placed (#374). A library's own series are never changed: a copy placed in another
-- one is only shown there. If that series goes, the copy is shown as its own library has it.
CREATE TABLE copy_series (
    copy_id TEXT PRIMARY KEY NOT NULL REFERENCES library_copy(id) ON DELETE CASCADE,
    connection_id TEXT NOT NULL REFERENCES library_connection(id) ON DELETE CASCADE,
    upstream_series TEXT NOT NULL,
    -- A person chose the series. The rules never replace that.
    by_person INTEGER NOT NULL CHECK (by_person IN (0, 1))
) STRICT, WITHOUT ROWID;
CREATE INDEX copy_series_target ON copy_series(connection_id, upstream_series);

-- One row for each copy that was fitted in. Undo empties `fitted` and keeps the row, so that the same is not done again
-- by itself. A book has at most one question, ever.
CREATE TABLE copy_fit (
    copy_id TEXT PRIMARY KEY NOT NULL REFERENCES library_copy(id) ON DELETE CASCADE,
    -- What was changed, as JSON, exactly what undo takes back. NULL when nothing was, or it was undone.
    fitted TEXT,
    fitted_at INTEGER NOT NULL,
    undone_at INTEGER,
    question_id TEXT UNIQUE,
    question TEXT,
    answered_at INTEGER,
    CHECK ((question_id IS NULL) = (question IS NULL)),
    CHECK (answered_at IS NULL OR question IS NOT NULL)
) STRICT, WITHOUT ROWID;

-- The same as before, and now with the one person who sees the copy.
DROP VIEW private_copy;
CREATE VIEW private_copy AS
    SELECT c.id, c.work_id, a.owner_id FROM library_copy c JOIN folder_entry f ON f.id = c.upstream_chapter
    JOIN added_library a ON a.connection_id = f.connection_id
    WHERE c.connection_id = 'native-folders' AND a.shared = 0;

-- Who added a copy. They are not told about it as if it were news.
CREATE VIEW added_copy AS
    SELECT c.id, b.reader_id FROM added_book b JOIN library_copy c
    ON c.connection_id = 'native-folders' AND c.upstream_chapter = b.entry_id
    WHERE b.state = 'added';

-- What a person said a copy does not belong to.
CREATE TABLE copy_apart (
    copy_id TEXT NOT NULL REFERENCES library_copy(id) ON DELETE CASCADE,
    about TEXT NOT NULL CHECK (about IN ('book', 'series', 'author')),
    target TEXT NOT NULL,
    at INTEGER NOT NULL,
    PRIMARY KEY (copy_id, about, target)
) STRICT, WITHOUT ROWID;
