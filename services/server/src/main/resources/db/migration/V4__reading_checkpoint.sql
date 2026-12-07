CREATE TABLE reading_checkpoint (
    principal_id TEXT NOT NULL REFERENCES library_reader(id),
    edition_id TEXT NOT NULL REFERENCES reading_edition(id),
    href TEXT NOT NULL,
    utf16_offset INTEGER NOT NULL CHECK (utf16_offset >= 0),
    revision INTEGER NOT NULL CHECK (revision > 0),
    PRIMARY KEY (principal_id, edition_id)
);

CREATE TABLE reading_checkpoint_receipt (
    principal_id TEXT NOT NULL REFERENCES library_reader(id),
    operation_id TEXT NOT NULL,
    edition_id TEXT NOT NULL REFERENCES reading_edition(id),
    href TEXT NOT NULL,
    utf16_offset INTEGER NOT NULL CHECK (utf16_offset >= 0),
    expected_revision INTEGER NOT NULL,
    revision INTEGER NOT NULL,
    PRIMARY KEY (principal_id, operation_id)
);

CREATE TABLE reading_resource (
    edition_id TEXT NOT NULL REFERENCES reading_edition(id),
    href TEXT NOT NULL,
    text TEXT NOT NULL,
    sha256 TEXT NOT NULL,
    PRIMARY KEY (edition_id, href)
);
