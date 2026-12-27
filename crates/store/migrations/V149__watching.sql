-- Watching films (#409). A film's place is this reader's own and has nothing to do with any reading place.

-- What a film or series is filed under, so that a shelf can be read in order a page at a time. Seasons and episodes
-- have none. The indexes ask only whether there is one: a condition such as kind = 'FILM' would make SQLite prepare
-- every query that binds the column anew each time it is asked.
ALTER TABLE screen_works ADD COLUMN filed TEXT;
UPDATE screen_works SET filed = CASE
    WHEN name LIKE 'the %' THEN substr(name, 5)
    WHEN name LIKE 'an %' THEN substr(name, 4)
    WHEN name LIKE 'a %' THEN substr(name, 3)
    ELSE name END
WHERE kind IN ('FILM', 'SERIES');
CREATE INDEX screen_works_filed ON screen_works(filed, id) WHERE filed IS NOT NULL;
CREATE INDEX screen_works_added ON screen_works(added_at, id) WHERE filed IS NOT NULL;

-- Until now only the files of trailers were kept. An empty revision differs from every other one, so each plugin is
-- asked about everything it has once more.
UPDATE video_items SET revision = '';

-- The folders or libraries a plugin has, so that an admin can say who may watch each.
CREATE TABLE video_sections (
    source TEXT NOT NULL REFERENCES video_sources(source) ON DELETE CASCADE,
    section TEXT NOT NULL,
    name TEXT NOT NULL,
    PRIMARY KEY (source, section)
) STRICT, WITHOUT ROWID;

CREATE TABLE video_descriptions (
    source TEXT NOT NULL,
    item TEXT NOT NULL,
    summary TEXT CHECK (length(summary) BETWEEN 1 AND 10000),
    -- A JSON list of words, as the plugin gave them.
    genres TEXT NOT NULL,
    PRIMARY KEY (source, item),
    FOREIGN KEY (source, item) REFERENCES video_items(source, item) ON DELETE CASCADE
) STRICT, WITHOUT ROWID;

-- Where a picture is. The server opens it itself when somebody looks at it, so a plugin never learns that.
CREATE TABLE video_pictures (
    source TEXT NOT NULL,
    item TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('POSTER', 'BACKDROP', 'STILL')),
    folder TEXT NOT NULL,
    path TEXT NOT NULL,
    stamp TEXT NOT NULL,
    PRIMARY KEY (source, item, kind),
    FOREIGN KEY (source, item) REFERENCES video_items(source, item) ON DELETE CASCADE
) STRICT, WITHOUT ROWID;

-- What the server read in the file itself. A row without a length or picture says the file was looked at in vain.
CREATE TABLE video_contents (
    source TEXT NOT NULL,
    item TEXT NOT NULL,
    version TEXT NOT NULL,
    duration_ms INTEGER CHECK (duration_ms > 0),
    picture TEXT,
    width INTEGER NOT NULL DEFAULT 0,
    height INTEGER NOT NULL DEFAULT 0,
    -- JSON: a list of codecs, and a list of chapters with `startMs` and `title`.
    sounds TEXT NOT NULL DEFAULT '[]',
    marks TEXT NOT NULL DEFAULT '[]',
    PRIMARY KEY (source, item, version),
    FOREIGN KEY (source, item, version) REFERENCES video_versions(source, item, version) ON DELETE CASCADE
) STRICT, WITHOUT ROWID;

-- Where each reader is in a film or episode. It names the film, not a file, so it stays when the file moves, when the
-- plugin is removed, and for another copy.
CREATE TABLE watch_places (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    work TEXT NOT NULL REFERENCES screen_works(id) ON DELETE CASCADE,
    at_ms INTEGER NOT NULL CHECK (at_ms >= 0),
    duration_ms INTEGER CHECK (duration_ms > 0),
    -- When it was last watched to the end. It stays while the film is watched once more.
    finished_at INTEGER,
    -- 1 while the reader is somewhere in the middle.
    going INTEGER NOT NULL CHECK (going IN (0, 1)),
    changed_at INTEGER NOT NULL,
    -- The device the place came from, by the name its owner knows it by.
    said_by TEXT,
    PRIMARY KEY (principal_id, work)
) STRICT, WITHOUT ROWID;
CREATE INDEX watch_places_work ON watch_places(work);
CREATE INDEX watch_places_latest ON watch_places(principal_id, changed_at);

CREATE TABLE watch_history (
    id TEXT PRIMARY KEY NOT NULL,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    work TEXT NOT NULL REFERENCES screen_works(id) ON DELETE CASCADE,
    started_at INTEGER NOT NULL,
    ended_at INTEGER NOT NULL,
    CHECK (ended_at >= started_at)
) STRICT;
CREATE INDEX watch_history_reader ON watch_history(principal_id, started_at);
CREATE INDEX watch_history_work ON watch_history(work);

-- Titles a reader keeps off every shared screen. A series is kept off with all its episodes.
CREATE TABLE watch_off_tv (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    work TEXT NOT NULL REFERENCES screen_works(id) ON DELETE CASCADE,
    PRIMARY KEY (principal_id, work)
) STRICT, WITHOUT ROWID;
CREATE INDEX watch_off_tv_work ON watch_off_tv(work);
