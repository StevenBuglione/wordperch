-- The cover someone chose for a book, instead of the one its file or its library has. The picture exists nowhere else, so it
-- is kept here, where a backup holds it. Without a picture they chose the cover the app draws. It belongs to one copy: for a
-- private copy only its owner sees it, for any other everyone who has the book. The picture stays last, so that the rest is
-- read without it.
CREATE TABLE own_cover (
    copy_id TEXT PRIMARY KEY NOT NULL REFERENCES library_copy(id) ON DELETE CASCADE,
    version TEXT,
    chosen_by TEXT REFERENCES library_reader(id) ON DELETE SET NULL,
    chosen_at INTEGER NOT NULL,
    picture BLOB,
    CHECK ((version IS NULL) = (picture IS NULL))
) STRICT;
