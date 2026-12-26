-- Audiobooks among the files of a folder library (#127). Each one is also a copy in the catalogue, where its
-- `upstream_chapter` is the audiobook's ID and `recorded` is 1. Which book a copy belongs to is decided there.

-- Each audio file and what was read in it, so a file is only read again after it changed. `told` is JSON, or NULL when
-- the file couldn't be read. `mark` names the content, so a renamed or moved file is recognised.
CREATE TABLE audiobook_file (
    connection_id TEXT NOT NULL REFERENCES folder_source(connection_id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    stamp TEXT NOT NULL,
    bytes INTEGER NOT NULL CHECK (bytes >= 0),
    mark TEXT NOT NULL,
    told TEXT,
    -- Whether the books were worked out with this file as it is now.
    placed INTEGER NOT NULL DEFAULT 0 CHECK (placed IN (0, 1)),
    recording_id TEXT REFERENCES audiobook_recording(id) ON DELETE SET NULL,
    PRIMARY KEY (connection_id, path)
) STRICT, WITHOUT ROWID;
CREATE INDEX audiobook_file_recording ON audiobook_file(recording_id);

CREATE TABLE audiobook (
    id TEXT PRIMARY KEY NOT NULL,
    connection_id TEXT NOT NULL REFERENCES folder_source(connection_id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    -- A JSON array of names.
    authors TEXT NOT NULL,
    series TEXT,
    language TEXT,
    about TEXT,
    year INTEGER,
    isbn TEXT,
    -- The file whose cover is shown: a picture, or audio with a picture inside.
    cover TEXT,
    added_at INTEGER NOT NULL,
    -- Kept while its files are gone, so that a reader's place comes back with them.
    missing_since INTEGER
) STRICT;
CREATE INDEX audiobook_library ON audiobook(connection_id, title);

-- One recording of an audiobook. There can be several, each by its own narrator.
CREATE TABLE audiobook_recording (
    id TEXT PRIMARY KEY NOT NULL,
    audiobook_id TEXT NOT NULL REFERENCES audiobook(id) ON DELETE CASCADE,
    narrator TEXT,
    state TEXT NOT NULL CHECK (state IN ('ready', 'protected', 'unreadable')),
    -- Files of this recording that couldn't be read and are left out.
    left_out INTEGER NOT NULL DEFAULT 0,
    length_ms INTEGER,
    -- Names the parts and their order. A place is only taken from a player that has the same ones.
    version TEXT NOT NULL
) STRICT;
CREATE INDEX audiobook_recording_book ON audiobook_recording(audiobook_id);

CREATE TABLE audiobook_part (
    recording_id TEXT NOT NULL REFERENCES audiobook_recording(id) ON DELETE CASCADE,
    part INTEGER NOT NULL CHECK (part >= 0),
    path TEXT NOT NULL,
    stamp TEXT NOT NULL,
    mark TEXT NOT NULL,
    format TEXT NOT NULL,
    bytes INTEGER NOT NULL,
    length_ms INTEGER,
    PRIMARY KEY (recording_id, part)
) STRICT, WITHOUT ROWID;

CREATE TABLE audiobook_chapter (
    recording_id TEXT NOT NULL,
    chapter INTEGER NOT NULL CHECK (chapter >= 0),
    title TEXT,
    part INTEGER NOT NULL,
    start_ms INTEGER NOT NULL CHECK (start_ms >= 0),
    end_ms INTEGER,
    PRIMARY KEY (recording_id, chapter),
    FOREIGN KEY (recording_id, part) REFERENCES audiobook_part(recording_id, part) ON DELETE CASCADE
) STRICT, WITHOUT ROWID;

-- Where each reader is, with the same revision check as a place in a text.
CREATE TABLE audiobook_place (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    recording_id TEXT NOT NULL REFERENCES audiobook_recording(id) ON DELETE CASCADE,
    part INTEGER NOT NULL CHECK (part >= 0),
    at_ms INTEGER NOT NULL CHECK (at_ms >= 0),
    revision INTEGER NOT NULL CHECK (revision > 0),
    saved_at INTEGER NOT NULL,
    saved_by TEXT,
    PRIMARY KEY (principal_id, recording_id)
) STRICT, WITHOUT ROWID;

-- The newest saves of each reader's place, so that a save sent twice counts once.
CREATE TABLE audiobook_place_receipt (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    operation_id TEXT NOT NULL,
    recording_id TEXT NOT NULL REFERENCES audiobook_recording(id) ON DELETE CASCADE,
    part INTEGER NOT NULL,
    at_ms INTEGER NOT NULL,
    expected_revision INTEGER NOT NULL,
    revision INTEGER NOT NULL,
    PRIMARY KEY (principal_id, operation_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX audiobook_place_receipt_age ON audiobook_place_receipt(recording_id, principal_id, revision);

-- What a reader chose to hear under a recording, apart from what they chose for the same book's text. Chapter -1 is the
-- whole recording. The rest is as in reader_music.
CREATE TABLE audiobook_music (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    recording_id TEXT NOT NULL REFERENCES audiobook_recording(id) ON DELETE CASCADE,
    chapter INTEGER NOT NULL CHECK (chapter >= -1),
    kind TEXT NOT NULL CHECK (kind IN ('album', 'playlist', 'track', 'none')),
    source TEXT NOT NULL,
    item TEXT NOT NULL,
    title TEXT NOT NULL,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (principal_id, recording_id, chapter),
    CHECK ((kind = 'none') = (source = '')),
    CHECK ((source = '') = (item = ''))
) STRICT, WITHOUT ROWID;

CREATE TABLE audiobook_music_on (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    recording_id TEXT NOT NULL REFERENCES audiobook_recording(id) ON DELETE CASCADE,
    switched_on INTEGER NOT NULL CHECK (switched_on IN (0, 1)),
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (principal_id, recording_id)
) STRICT, WITHOUT ROWID;

-- The few recordings among all the copies, and a folder's copy by its own ID.
ALTER TABLE catalog_book ADD COLUMN recorded INTEGER NOT NULL DEFAULT 0 CHECK (recorded IN (0, 1));
CREATE INDEX catalog_book_recording ON catalog_book(book_id) WHERE recorded = 1;
CREATE INDEX library_copy_native ON library_copy(upstream_chapter) WHERE connection_id = 'native-folders';

-- A join that nobody asked for: one author with the same name in a library that the same readers see. Taking it back
-- keeps the two apart, so that the next scan doesn't join them again.
ALTER TABLE tidy_step ADD COLUMN itself INTEGER NOT NULL DEFAULT 0 CHECK (itself IN (0, 1));

-- The libraries a source showed a reader at their last sync, as a JSON array. Without it nobody knows whether two
-- libraries have the same readers.
ALTER TABLE catalog_sync ADD COLUMN libraries TEXT;
