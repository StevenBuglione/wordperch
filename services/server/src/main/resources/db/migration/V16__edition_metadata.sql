CREATE TABLE edition_metadata (
    edition_id TEXT PRIMARY KEY REFERENCES reading_edition(id),
    fields TEXT NOT NULL
);
