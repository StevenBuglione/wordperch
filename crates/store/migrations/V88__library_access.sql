ALTER TABLE library_member_account ADD COLUMN upstream_created TEXT;
ALTER TABLE library_connection ADD COLUMN saved_provider TEXT;
UPDATE library_connection SET saved_provider=(SELECT provider FROM library_member WHERE connection_id=library_connection.id) WHERE generation IS NULL;
CREATE TABLE library_priority (
    connection_id TEXT PRIMARY KEY REFERENCES library_connection(id),
    rank INTEGER NOT NULL CHECK (rank >= 0)
);
CREATE TABLE library_copy_edition (
    copy_id TEXT NOT NULL REFERENCES library_copy(id) ON DELETE CASCADE,
    edition_id TEXT NOT NULL REFERENCES reading_edition(id) ON DELETE CASCADE,
    PRIMARY KEY(copy_id,edition_id)
);
CREATE INDEX library_copy_edition_edition ON library_copy_edition(edition_id);
