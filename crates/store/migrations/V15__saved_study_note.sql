CREATE TABLE saved_study_note (
    id TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL REFERENCES library_reader(id),
    edition_id TEXT NOT NULL,
    href TEXT NOT NULL,
    source_job TEXT NOT NULL,
    content TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    UNIQUE(principal_id,source_job),
    FOREIGN KEY(edition_id,href) REFERENCES reading_resource(edition_id,href)
);
CREATE INDEX saved_study_note_by_book ON saved_study_note(principal_id,edition_id,created_at DESC);
