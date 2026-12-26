-- Films and the books they belong to (#408). A `screen_work` is this server's own record of a film or series. It exists
-- because an admin linked a book to it, or because a video plugin has a copy of it, and it stays while either is true.
CREATE TABLE screen_works (
    id TEXT PRIMARY KEY NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('FILM', 'SERIES', 'SEASON', 'EPISODE')),
    parent TEXT REFERENCES screen_works(id) ON DELETE CASCADE,
    number INTEGER CHECK (number >= 0),
    title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 500),
    -- The title in small letters without marks, to search and compare by.
    name TEXT NOT NULL,
    year INTEGER CHECK (year BETWEEN 1800 AND 9999),
    minimum_age INTEGER CHECK (minimum_age BETWEEN 0 AND 99),
    added_at INTEGER NOT NULL
) STRICT;
CREATE INDEX screen_works_parent ON screen_works(parent);
CREATE INDEX screen_works_name ON screen_works(name);

-- What a copy is recognised by when its plugin comes back or another one brings the same film. The kind 'name' is a
-- title and year an admin once said is this film. An equal name alone never joins anything.
CREATE TABLE screen_identifiers (
    work TEXT NOT NULL REFERENCES screen_works(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('imdb', 'tmdb', 'tvdb', 'wikidata', 'name')),
    value TEXT NOT NULL CHECK (length(value) BETWEEN 1 AND 600),
    PRIMARY KEY (work, kind, value)
) STRICT, WITHOUT ROWID;
CREATE INDEX screen_identifiers_value ON screen_identifiers(kind, value);

-- The films of a book, or of every book in a series. The series is named as its library names it.
CREATE TABLE screen_links (
    id TEXT PRIMARY KEY NOT NULL,
    book_work TEXT REFERENCES library_series(id) ON DELETE CASCADE,
    connection_id TEXT REFERENCES library_connection(id) ON DELETE CASCADE,
    book_series TEXT,
    work TEXT NOT NULL REFERENCES screen_works(id) ON DELETE CASCADE,
    relation TEXT NOT NULL CHECK (relation IN ('ADAPTATION', 'LOOSELY_BASED', 'NOVELISATION', 'ABOUT')),
    -- Who said it: 'admin', or the source a suggestion came from.
    said_by TEXT NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('SUGGESTED', 'CONFIRMED', 'REFUSED')),
    decided_by TEXT REFERENCES library_reader(id) ON DELETE SET NULL,
    decided_at INTEGER NOT NULL,
    CHECK ((book_series IS NULL) = (connection_id IS NULL)),
    CHECK ((book_work IS NULL) <> (book_series IS NULL))
) STRICT;
CREATE UNIQUE INDEX screen_links_book ON screen_links(book_work, work) WHERE book_work IS NOT NULL;
CREATE UNIQUE INDEX screen_links_series ON screen_links(connection_id, book_series, work) WHERE book_series IS NOT NULL;
CREATE INDEX screen_links_work ON screen_links(work);
CREATE INDEX screen_links_decided_by ON screen_links(decided_by);

-- A video plugin this server has asked for its list. The row stays when the plugin is removed, with who may watch.
CREATE TABLE video_sources (
    source TEXT PRIMARY KEY NOT NULL,
    first_at INTEGER NOT NULL,
    -- When its whole list was last read, or null while that has never worked.
    synced_at INTEGER
) STRICT, WITHOUT ROWID;

-- What each plugin says it has, so that no page ever waits for a plugin.
CREATE TABLE video_items (
    source TEXT NOT NULL REFERENCES video_sources(source) ON DELETE CASCADE,
    item TEXT NOT NULL,
    revision TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('FILM', 'SERIES', 'SEASON', 'EPISODE', 'COLLECTION', 'CLIP')),
    parent TEXT,
    number INTEGER,
    title TEXT NOT NULL,
    year INTEGER,
    section TEXT NOT NULL DEFAULT '',
    minimum_age INTEGER,
    clip TEXT,
    PRIMARY KEY (source, item)
) STRICT, WITHOUT ROWID;
CREATE INDEX video_items_parent ON video_items(source, parent);

CREATE TABLE video_item_identifiers (
    source TEXT NOT NULL,
    item TEXT NOT NULL,
    kind TEXT NOT NULL,
    value TEXT NOT NULL,
    PRIMARY KEY (source, item, kind, value),
    FOREIGN KEY (source, item) REFERENCES video_items(source, item) ON DELETE CASCADE
) STRICT, WITHOUT ROWID;

-- `folder`, `path` and `stamp` are a cache for opening a file, refreshed each time the list is read. Nothing refers to
-- them: a link names a film, and a film names its copies.
CREATE TABLE video_versions (
    source TEXT NOT NULL,
    item TEXT NOT NULL,
    version TEXT NOT NULL,
    folder TEXT NOT NULL,
    path TEXT NOT NULL,
    stamp TEXT NOT NULL,
    PRIMARY KEY (source, item, version),
    FOREIGN KEY (source, item) REFERENCES video_items(source, item) ON DELETE CASCADE
) STRICT, WITHOUT ROWID;

CREATE TABLE screen_copies (
    source TEXT NOT NULL,
    item TEXT NOT NULL,
    work TEXT NOT NULL REFERENCES screen_works(id) ON DELETE CASCADE,
    PRIMARY KEY (source, item),
    FOREIGN KEY (source, item) REFERENCES video_items(source, item) ON DELETE CASCADE
) STRICT, WITHOUT ROWID;
CREATE INDEX screen_copies_work ON screen_copies(work);

-- Nobody but the admins there were when a plugin was first asked may watch what it has, until an admin says so. An
-- empty section is the whole source.
CREATE TABLE video_access (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    source TEXT NOT NULL REFERENCES video_sources(source) ON DELETE CASCADE,
    section TEXT NOT NULL DEFAULT '',
    given_at INTEGER NOT NULL,
    PRIMARY KEY (principal_id, source, section)
) STRICT, WITHOUT ROWID;
CREATE INDEX video_access_source ON video_access(source);
