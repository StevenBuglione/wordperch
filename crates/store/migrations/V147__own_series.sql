-- The series and the number of a book from a connected library can be changed too (#394). SQLite can't widen a check, so
-- the table is made again with every row as it was.
CREATE TABLE new_own_detail (
    copy_id TEXT NOT NULL REFERENCES library_copy(id) ON DELETE CASCADE,
    field TEXT NOT NULL CHECK (field IN ('title', 'authors', 'series', 'number', 'description', 'date', 'language')),
    value TEXT NOT NULL,
    edited_by TEXT REFERENCES library_reader(id) ON DELETE SET NULL,
    edited_at INTEGER NOT NULL,
    PRIMARY KEY (copy_id, field)
) STRICT;
INSERT INTO new_own_detail(copy_id, field, value, edited_by, edited_at)
SELECT copy_id, field, value, edited_by, edited_at FROM own_detail;
DROP TABLE own_detail;
ALTER TABLE new_own_detail RENAME TO own_detail;
