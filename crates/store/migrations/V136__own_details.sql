-- What someone changed about a book from a connected library. It is kept here only and never sent to that library. It belongs
-- to one copy and stays on top of what the library says at every sync. A value of null says that the book has none.
CREATE TABLE own_detail (
    copy_id TEXT NOT NULL REFERENCES library_copy(id) ON DELETE CASCADE,
    field TEXT NOT NULL CHECK (field IN ('title', 'authors', 'description', 'date', 'language')),
    value TEXT NOT NULL,
    edited_by TEXT REFERENCES library_reader(id) ON DELETE SET NULL,
    edited_at INTEGER NOT NULL,
    PRIMARY KEY (copy_id, field)
) STRICT;

-- What the library itself says about a copy with such a change, as of its last sync. Taking a change back shows this.
CREATE TABLE found_detail (
    copy_id TEXT PRIMARY KEY NOT NULL REFERENCES library_copy(id) ON DELETE CASCADE,
    fields TEXT NOT NULL
) STRICT;
