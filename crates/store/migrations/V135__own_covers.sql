-- The cover someone chose for a book, instead of the one its file or its library has. The picture exists nowhere else, so it
-- is kept here, where a backup holds it. It belongs to one copy: for a private copy only its owner sees it, for any other
-- everyone who has that copy.
CREATE TABLE own_cover (
    copy_id TEXT PRIMARY KEY NOT NULL REFERENCES library_copy(id) ON DELETE CASCADE,
    version TEXT NOT NULL,
    picture BLOB NOT NULL,
    chosen_by TEXT REFERENCES library_reader(id) ON DELETE SET NULL,
    chosen_at INTEGER NOT NULL
) STRICT;
