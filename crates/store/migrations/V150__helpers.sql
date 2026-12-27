-- What readers keep running for themselves (#422). Times are in seconds. Everything here belongs to one reader and goes
-- when they go. 'file' is the helper as it was kept, 'chosen' the words they picked, both JSON.
CREATE TABLE helper (
    id TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    example TEXT,
    name TEXT NOT NULL,
    icon TEXT NOT NULL,
    file TEXT NOT NULL,
    chosen TEXT NOT NULL,
    version INTEGER NOT NULL DEFAULT 1,
    -- 'stopped' is by itself, after three failed runs in a row.
    state TEXT NOT NULL DEFAULT 'on' CHECK (state IN ('on', 'paused', 'stopped')),
    on_tv INTEGER NOT NULL DEFAULT 0 CHECK (on_tv IN (0, 1)),
    messages INTEGER NOT NULL DEFAULT 1 CHECK (messages BETWEEN 0 AND 3),
    -- The request that made it, so that a repeat doesn't make another.
    operation TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    changed_at INTEGER NOT NULL,
    UNIQUE (principal_id, operation)
) STRICT;

-- What it said each time it was kept, the newest twenty.
CREATE TABLE helper_version (
    helper_id TEXT NOT NULL REFERENCES helper(id) ON DELETE CASCADE,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    version INTEGER NOT NULL,
    file TEXT NOT NULL,
    chosen TEXT NOT NULL,
    made_at INTEGER NOT NULL,
    PRIMARY KEY (helper_id, version)
) STRICT;

-- When each running helper is next due. 'next_day' is the reader's own day, counted from 1970: it only ever moves on, so one
-- day is never done twice, whatever the clock does. 'look_at' is later than 'next_at' while the library can't be reached.
CREATE TABLE helper_due (
    helper_id TEXT NOT NULL REFERENCES helper(id) ON DELETE CASCADE,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    rule TEXT NOT NULL,
    nth INTEGER NOT NULL,
    next_at INTEGER NOT NULL,
    next_day INTEGER NOT NULL,
    look_at INTEGER NOT NULL,
    PRIMARY KEY (helper_id, rule, nth)
) STRICT;
CREATE INDEX helper_due_look ON helper_due(look_at);

-- What it has collected. 'value' is the row as JSON; 'book_id' is the book it names, when it names one.
CREATE TABLE helper_row (
    helper_id TEXT NOT NULL REFERENCES helper(id) ON DELETE CASCADE,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    list TEXT NOT NULL,
    position INTEGER NOT NULL,
    book_id TEXT,
    value TEXT NOT NULL,
    PRIMARY KEY (helper_id, list, position)
) STRICT;
CREATE INDEX helper_row_book ON helper_row(principal_id, book_id);

-- Each time it ran. 'operation' names the due day, the press or what happened, so that none counts twice.
CREATE TABLE helper_run (
    id TEXT PRIMARY KEY,
    helper_id TEXT NOT NULL REFERENCES helper(id) ON DELETE CASCADE,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    version INTEGER NOT NULL,
    rule TEXT NOT NULL,
    because TEXT NOT NULL CHECK (because IN ('time', 'press', 'event')),
    operation TEXT NOT NULL,
    day INTEGER NOT NULL,
    at INTEGER NOT NULL,
    took_ms INTEGER NOT NULL,
    ended TEXT NOT NULL CHECK (ended IN ('done', 'nothing', 'missed', 'waiting', 'failed')),
    message TEXT,
    told INTEGER NOT NULL DEFAULT 0 CHECK (told IN (0, 1)),
    book_id TEXT,
    undone_at INTEGER,
    UNIQUE (helper_id, operation)
) STRICT;
CREATE INDEX helper_run_at ON helper_run(helper_id, at);
CREATE INDEX helper_run_book ON helper_run(principal_id, book_id);

-- The rows a run changed, as they were and as they became, for taking it back.
CREATE TABLE helper_run_row (
    run_id TEXT NOT NULL REFERENCES helper_run(id) ON DELETE CASCADE,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    list TEXT NOT NULL,
    book_id TEXT,
    before TEXT,
    after TEXT,
    PRIMARY KEY (run_id, position)
) STRICT;
CREATE INDEX helper_run_row_book ON helper_run_row(principal_id, book_id);

-- Where the reader's clock is, the language messages are written in and how many words they read a minute; whether they closed the card on Home, and whether an admin turned helpers off for them.
CREATE TABLE helper_reader (
    principal_id TEXT PRIMARY KEY REFERENCES library_reader(id) ON DELETE CASCADE,
    zone TEXT,
    language TEXT CHECK (language IN ('en', 'es')),
    pace INTEGER CHECK (pace > 0),
    offer_closed_at INTEGER,
    off INTEGER NOT NULL DEFAULT 0 CHECK (off IN (0, 1))
) STRICT;

-- Whether an admin turned helpers off for everybody.
CREATE TABLE helper_server (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    off INTEGER NOT NULL DEFAULT 0 CHECK (off IN (0, 1))
) STRICT;

-- A library's reader has a row for every book, nearly all of them unread. Helpers ask what is being read each time a
-- front page opens, so the few with a page read are found without walking past the rest.
CREATE INDEX catalog_progress_read ON catalog_progress(principal_id, connection_id) WHERE pages_read > 0;
