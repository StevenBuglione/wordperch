-- What the server found when it looked at a copy's cover (#381). A cover is looked at once, and again when the library
-- says the book changed, when the file served is another one, or when the rules change. The file itself is never touched.
CREATE TABLE cover_check (
    copy_id TEXT PRIMARY KEY NOT NULL REFERENCES library_copy(id) ON DELETE CASCADE,
    -- 'none': the library has no cover file for the book.
    verdict TEXT NOT NULL CHECK (verdict IN ('cover', 'plain', 'printed_page', 'blank', 'none')),
    -- The same picture is on the books of three or more unrelated writers.
    borrowed INTEGER NOT NULL DEFAULT 0 CHECK (borrowed IN (0, 1)),
    -- The SHA-256 of the file, and a very small version of it that finds the same picture on other books.
    digest BLOB,
    print BLOB,
    rules INTEGER NOT NULL,
    library_changed_at TEXT NOT NULL,
    checked_at INTEGER NOT NULL,
    CHECK ((verdict = 'none') = (digest IS NULL)),
    -- A file that can't be read as a picture is kept, without a print.
    CHECK (digest IS NOT NULL OR print IS NULL)
) STRICT, WITHOUT ROWID;

-- The books whose own cover a reader wants to see although the check would replace it.
CREATE TABLE reader_original_cover (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    book_id TEXT NOT NULL REFERENCES library_series(id) ON DELETE CASCADE,
    at INTEGER NOT NULL,
    PRIMARY KEY (principal_id, book_id)
) STRICT, WITHOUT ROWID;

-- The older highlight Home brought back on a day, so it stays the same all day and isn't repeated within 60 days. A day
-- without a note is one on which none was fit to show.
CREATE TABLE highlight_day (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    day INTEGER NOT NULL,
    note_id TEXT,
    PRIMARY KEY (principal_id, day)
) STRICT, WITHOUT ROWID;

-- The year a work first came out, one row for each place that says so: 'admin', 'library' or the name of a source. A year
-- before Christ is negative. The year of an edition stays in catalog_book.release_year.
CREATE TABLE work_first_published (
    book_id TEXT NOT NULL REFERENCES library_series(id) ON DELETE CASCADE,
    origin TEXT NOT NULL CHECK (length(origin) BETWEEN 1 AND 100),
    year INTEGER NOT NULL CHECK (year BETWEEN -9999 AND 9999 AND year <> 0),
    learned_at INTEGER NOT NULL,
    PRIMARY KEY (book_id, origin)
) STRICT, WITHOUT ROWID;
