-- Background music while reading (#113). The owner's own files are read in place and never changed: these tables hold
-- only what a scan found. A folder is a path under the music root, and '' is the root itself. skipped counts
-- symbolic links and names the server never opens. A track keeps its id when its file moves inside the folder. stamp is
-- the file whose tags were read, and only that file plays: a 'changed' track is listed but waits to be read again. album
-- is a hash of the folder, the album's artist and its title, or NULL. words is what a search looks in, in lower case.
CREATE TABLE music_folder (
    id TEXT PRIMARY KEY,
    directory TEXT NOT NULL UNIQUE,
    added_at INTEGER NOT NULL,
    scanned_at INTEGER,
    skipped INTEGER NOT NULL DEFAULT 0,
    failure TEXT
);

CREATE TABLE music_track (
    id TEXT PRIMARY KEY,
    folder_id TEXT NOT NULL REFERENCES music_folder(id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    stamp TEXT NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('new', 'changed', 'ready', 'unplayable', 'missing')),
    format TEXT,
    title TEXT NOT NULL,
    artist TEXT,
    album TEXT,
    album_title TEXT,
    album_artist TEXT,
    disc INTEGER,
    number INTEGER,
    seconds INTEGER,
    year INTEGER,
    genre TEXT,
    words TEXT NOT NULL,
    UNIQUE (folder_id, path)
);
CREATE INDEX music_track_title ON music_track(title COLLATE NOCASE, id) WHERE state IN ('ready', 'changed');
CREATE INDEX music_track_album ON music_track(album, album_title, disc, number)
    WHERE album IS NOT NULL AND state IN ('ready', 'changed');
CREATE INDEX music_track_waiting ON music_track(folder_id) WHERE state IN ('new', 'changed');

CREATE TABLE music_playlist (
    id TEXT PRIMARY KEY,
    folder_id TEXT NOT NULL REFERENCES music_folder(id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    stamp TEXT NOT NULL,
    title TEXT NOT NULL,
    UNIQUE (folder_id, path)
);

-- An entry names a file by its path, so a playlist read before its tracks, or after one came back, still plays.
CREATE TABLE music_playlist_entry (
    playlist_id TEXT NOT NULL REFERENCES music_playlist(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    path TEXT NOT NULL,
    PRIMARY KEY (playlist_id, position)
) WITHOUT ROWID;

-- Who may listen. source is 'server' for the owner's own files, or a plugin's id. No row means no music, for the owner
-- too.
CREATE TABLE music_access (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    source TEXT NOT NULL CHECK (length(source) BETWEEN 1 AND 64),
    given_at INTEGER NOT NULL,
    PRIMARY KEY (principal_id, source)
);

-- The speaker or app a reader chose in one plugin. One reader holds it at a time, and only that reader's own action
-- starts it. lost_at is set when it disappeared: nothing plays until the reader chooses or plays again.
CREATE TABLE music_destination (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    source TEXT NOT NULL CHECK (length(source) BETWEEN 1 AND 64),
    destination TEXT NOT NULL CHECK (length(destination) BETWEEN 1 AND 500),
    name TEXT NOT NULL,
    chosen_at INTEGER NOT NULL,
    used_at INTEGER NOT NULL,
    lost_at INTEGER,
    PRIMARY KEY (principal_id, source),
    UNIQUE (source, destination)
);

-- What a reader chose to hear. href and edition_id are '' for the whole book; otherwise they name one chapter of one
-- edition, as a bookmark does. kind 'none' is a real choice: no music here. No row means nothing was chosen.
CREATE TABLE reader_music (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    book_id TEXT NOT NULL,
    edition_id TEXT NOT NULL,
    href TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('album', 'playlist', 'track', 'none')),
    source TEXT NOT NULL,
    item TEXT NOT NULL,
    title TEXT NOT NULL,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (principal_id, book_id, edition_id, href),
    CHECK ((edition_id = '') = (href = '')),
    CHECK ((kind = 'none') = (source = '')),
    CHECK ((source = '') = (item = ''))
);

-- Whether music is on for a book. A chapter change starts music on another device only where the reader switched it on.
CREATE TABLE reader_music_book (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    book_id TEXT NOT NULL,
    switched_on INTEGER NOT NULL CHECK (switched_on IN (0, 1)),
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (principal_id, book_id)
);
