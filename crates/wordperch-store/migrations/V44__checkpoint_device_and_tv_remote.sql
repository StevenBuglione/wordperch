-- Which device saved the reading place, so another device can say "Living room TV is further on".
ALTER TABLE reading_checkpoint ADD COLUMN saved_by TEXT;

-- What a paired TV shows now, as the TV reports it every few seconds while it is open.
CREATE TABLE display_now (
    device_id TEXT PRIMARY KEY REFERENCES display_device(id) ON DELETE CASCADE,
    principal_id TEXT NOT NULL,
    book_id TEXT,
    edition_id TEXT,
    title TEXT,
    chapter TEXT,
    href TEXT,
    utf16_offset INTEGER,
    mode TEXT NOT NULL,
    playing INTEGER,
    updated_at INTEGER NOT NULL
);

-- What the reader's phone asked the TV to do; the TV takes each once, and an old one lapses.
CREATE TABLE display_remote_command (
    id TEXT PRIMARY KEY,
    device_id TEXT NOT NULL REFERENCES display_device(id) ON DELETE CASCADE,
    principal_id TEXT NOT NULL,
    action TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    taken_at INTEGER
);
CREATE INDEX display_remote_command_waiting ON display_remote_command(device_id, taken_at);
