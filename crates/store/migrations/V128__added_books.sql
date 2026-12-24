-- Books people add themselves. A library made for them is an ordinary library with the provider 'added' (one, for
-- everyone who may see it) or 'added-private' (one for each person). Its books are in folder_entry like those of a
-- folder, but the files are kept by their digest in assets/originals.
CREATE TABLE added_library (
    connection_id TEXT PRIMARY KEY NOT NULL REFERENCES folder_source(connection_id) ON DELETE CASCADE,
    -- A private library whose owner is gone is shown to nobody. It never becomes everyone's.
    owner_id TEXT UNIQUE REFERENCES library_reader(id) ON DELETE SET NULL,
    shared INTEGER NOT NULL CHECK (shared IN (0, 1)),
    CHECK (shared = 0 OR owner_id IS NULL)
) STRICT;
CREATE UNIQUE INDEX added_library_shared ON added_library(shared) WHERE shared = 1;

-- The copies of books that only one person sees. Nothing may join them to a book of others, or name them to others.
CREATE VIEW private_copy AS
    SELECT c.id, c.work_id FROM library_copy c JOIN folder_entry f ON f.id = c.upstream_chapter
    JOIN added_library a ON a.connection_id = f.connection_id
    WHERE c.connection_id = 'native-folders' AND a.shared = 0;

-- One file a person is adding or has added. What has arrived of it is the length of assets/adding/<id>.
CREATE TABLE added_book (
    id TEXT PRIMARY KEY NOT NULL,
    reader_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    -- The app's own name for the file, so that announcing it twice never makes two.
    key TEXT NOT NULL,
    name TEXT NOT NULL,
    bytes INTEGER NOT NULL CHECK (bytes >= 0),
    sha256 TEXT,
    audience TEXT NOT NULL CHECK (audience IN ('everyone', 'private')),
    state TEXT NOT NULL CHECK (state IN ('uploading', 'checking', 'added', 'already_there', 'failed')),
    reason TEXT,
    -- How often reading the file has begun. One that stops the server is given up instead of read forever.
    tries INTEGER NOT NULL DEFAULT 0,
    -- The book in a WordPerch library, or, for one that was there in another library, the book itself.
    entry_id TEXT,
    book_id TEXT,
    created_at INTEGER NOT NULL,
    changed_at INTEGER NOT NULL,
    UNIQUE (reader_id, key),
    CHECK ((state = 'failed') = (reason IS NOT NULL))
) STRICT;
CREATE INDEX added_book_state ON added_book(state, changed_at);
CREATE INDEX added_book_entry ON added_book(entry_id);

-- Files that may go once nothing lists them any more.
CREATE TABLE added_leftover (
    sha256 TEXT PRIMARY KEY NOT NULL,
    due_at INTEGER NOT NULL
) STRICT;

-- What each source said about a book: the file itself, and later the plugins that look books up. A book's details are
-- worked out from these again whenever a source comes, changes or goes. The book is named as its library names it.
CREATE TABLE book_record (
    id TEXT PRIMARY KEY NOT NULL,
    connection_id TEXT NOT NULL,
    book TEXT NOT NULL,
    -- 'file', or the plugin that answered.
    source TEXT NOT NULL,
    source_version TEXT,
    -- The source's own name for its record. For the file this is its digest.
    reference TEXT NOT NULL,
    -- The version of the shape that `fields` is written in.
    shape INTEGER NOT NULL,
    fetched_at INTEGER NOT NULL,
    fields TEXT NOT NULL,
    UNIQUE (connection_id, book, source)
) STRICT;

CREATE TABLE book_identifier (
    record_id TEXT NOT NULL REFERENCES book_record(id) ON DELETE CASCADE,
    level TEXT NOT NULL CHECK (level IN ('work', 'edition')),
    kind TEXT NOT NULL,
    value TEXT NOT NULL,
    PRIMARY KEY (record_id, level, kind, value)
) STRICT;
CREATE INDEX book_identifier_value ON book_identifier(kind, value);

-- What a person changed. It stays on top of every source. A value of null says that the book has none.
CREATE TABLE book_edit (
    connection_id TEXT NOT NULL,
    book TEXT NOT NULL,
    field TEXT NOT NULL,
    value TEXT NOT NULL,
    edited_by TEXT REFERENCES library_reader(id) ON DELETE SET NULL,
    edited_at INTEGER NOT NULL,
    PRIMARY KEY (connection_id, book, field)
) STRICT;
