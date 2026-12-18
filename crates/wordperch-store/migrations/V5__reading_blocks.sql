CREATE TABLE reading_block (
    edition_id TEXT NOT NULL REFERENCES reading_edition(id),
    id TEXT NOT NULL,
    href TEXT NOT NULL,
    spine_index INTEGER NOT NULL CHECK (spine_index >= 0),
    start_utf16 INTEGER NOT NULL CHECK (start_utf16 >= 0),
    end_utf16 INTEGER NOT NULL CHECK (end_utf16 >= start_utf16),
    sha256 TEXT NOT NULL,
    PRIMARY KEY(edition_id, id),
    UNIQUE(edition_id, href, start_utf16),
    FOREIGN KEY(edition_id, href) REFERENCES reading_resource(edition_id, href)
);
