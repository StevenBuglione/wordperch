CREATE TABLE display_reader_session (
    device_id TEXT PRIMARY KEY REFERENCES display_device(id) ON DELETE CASCADE,
    edition_id TEXT NOT NULL,
    href TEXT NOT NULL,
    utf16_offset INTEGER NOT NULL,
    title TEXT NOT NULL,
    owner_session BLOB NOT NULL,
    expires_at INTEGER NOT NULL,
    FOREIGN KEY(edition_id, href) REFERENCES reading_resource(edition_id, href)
);
