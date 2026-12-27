-- Subtitles in files beside a film (#409). The server opens one itself, only while the film plays, so a plugin never
-- learns that.
CREATE TABLE video_subtitles (
    source TEXT NOT NULL,
    item TEXT NOT NULL,
    version TEXT NOT NULL,
    -- The order the plugin named them in.
    place INTEGER NOT NULL,
    folder TEXT NOT NULL,
    path TEXT NOT NULL,
    stamp TEXT NOT NULL,
    -- A language tag such as pt-BR. NULL when the file's name doesn't say.
    language TEXT,
    name TEXT,
    -- 1: only what is in another language than the film's.
    forced INTEGER NOT NULL CHECK (forced IN (0, 1)),
    -- 1: the sounds are written out too.
    sounds INTEGER NOT NULL CHECK (sounds IN (0, 1)),
    PRIMARY KEY (source, item, version, place),
    FOREIGN KEY (source, item, version) REFERENCES video_versions(source, item, version) ON DELETE CASCADE
) STRICT, WITHOUT ROWID;

-- Until now nobody asked for them. An empty revision differs from every other one, so each plugin is asked about
-- everything it has once more.
UPDATE video_items SET revision = '';
