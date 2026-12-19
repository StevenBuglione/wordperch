-- Collections and smart shelves (#135). Each belongs to one reader. A collection lists books by hand, in the reader's
-- order, and may be shared with the household to read. A smart shelf keeps rules (JSON) and lists whatever matches.
CREATE TABLE reader_shelf (
    id TEXT PRIMARY KEY CHECK (length(id) BETWEEN 8 AND 64),
    principal_id TEXT NOT NULL REFERENCES library_reader(id),
    kind TEXT NOT NULL CHECK (kind IN ('collection', 'smart')),
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 80),
    description TEXT CHECK (description IS NULL OR length(description) <= 500),
    rules TEXT,
    sort TEXT NOT NULL DEFAULT 'added' CHECK (sort IN ('added', 'title', 'author', 'manual')),
    shared INTEGER NOT NULL DEFAULT 0 CHECK (shared IN (0, 1)),
    home INTEGER NOT NULL DEFAULT 0 CHECK (home IN (0, 1)),
    position INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    CHECK ((kind = 'smart') = (rules IS NOT NULL)),
    CHECK (kind = 'collection' OR (shared = 0 AND sort <> 'manual'))
);
CREATE INDEX reader_shelf_principal ON reader_shelf(principal_id, position);
CREATE INDEX reader_shelf_shared ON reader_shelf(shared) WHERE shared = 1;

CREATE TABLE reader_shelf_book (
    principal_id TEXT NOT NULL REFERENCES library_reader(id),
    shelf_id TEXT NOT NULL REFERENCES reader_shelf(id) ON DELETE CASCADE,
    book_id TEXT NOT NULL CHECK (length(book_id) BETWEEN 1 AND 200),
    position INTEGER NOT NULL,
    added_at INTEGER NOT NULL,
    PRIMARY KEY (shelf_id, book_id)
);
CREATE INDEX reader_shelf_book_order ON reader_shelf_book(shelf_id, position);
CREATE INDEX reader_shelf_book_book ON reader_shelf_book(principal_id, book_id);

-- Each book's format for smart shelves: "epub", "pdf" or "comic". The catalog reads every series again on its next sync.
ALTER TABLE catalog_book ADD COLUMN format TEXT CHECK (format IS NULL OR format IN ('epub', 'pdf', 'comic'));
CREATE INDEX catalog_book_format ON catalog_book(connection_id, format);
