CREATE TABLE checkpoint_recovery (
    verifier BLOB PRIMARY KEY,
    previous_principal TEXT NOT NULL REFERENCES library_reader(id),
    previous_edition TEXT NOT NULL,
    href TEXT NOT NULL,
    utf16_offset INTEGER NOT NULL,
    operation_id TEXT NOT NULL UNIQUE,
    expires_at INTEGER NOT NULL,
    accepted_principal TEXT REFERENCES library_reader(id),
    accepted_edition TEXT REFERENCES reading_edition(id),
    FOREIGN KEY(previous_edition, href) REFERENCES reading_resource(edition_id, href)
);
CREATE INDEX checkpoint_recovery_expiry ON checkpoint_recovery(expires_at);
