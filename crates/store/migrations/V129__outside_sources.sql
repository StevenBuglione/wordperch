-- What outside sources say about a book's writer (#372). A source is a plugin, and the server decides whom to ask, how
-- often, and which answer is shown.

-- Each plugin that is installed, whether it may be asked, and how much it was asked today. 'enabled' needs both the plugin to
-- be on and an admin's agreement below. 'rest_until' is when it may be asked again after it said that it was asked too often,
-- or after it failed several times in a row.
CREATE TABLE source_state (
    source TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    enabled INTEGER NOT NULL CHECK (enabled IN (0, 1)),
    day INTEGER NOT NULL DEFAULT 0,
    requests INTEGER NOT NULL DEFAULT 0,
    failures INTEGER NOT NULL DEFAULT 0,
    rest_until INTEGER NOT NULL DEFAULT 0
) STRICT, WITHOUT ROWID;

-- What an admin agreed to in the app: the hosts a source may ask and what it may supply, as a JSON array. Without a row
-- nothing is asked, also when the plugin came installed and approved. A version that lists more needs a new agreement.
CREATE TABLE source_agreement (
    source TEXT PRIMARY KEY NOT NULL,
    asks TEXT NOT NULL
) STRICT, WITHOUT ROWID;

-- The order an admin chose, for people and for books. A source that isn't here comes after those that are.
CREATE TABLE source_order (
    subject TEXT NOT NULL CHECK (subject IN ('people', 'books')),
    source TEXT NOT NULL,
    position INTEGER NOT NULL,
    PRIMARY KEY (subject, source)
) STRICT, WITHOUT ROWID;

-- One source's answer about one writer, kept as it came after the checks. 'candidate' was found by a search and is still to
-- be read. 'ambiguous' could be more than one person, so nothing is shown. 'no_way' says that the source has nothing to go
-- by yet. The record stays when a later question fails. 'languages' lists, with spaces between, those the source was asked
-- for a biography in, so that it is asked once for each.
CREATE TABLE person_record (
    connection_id TEXT NOT NULL REFERENCES library_connection(id) ON DELETE CASCADE,
    person_id TEXT NOT NULL,
    source TEXT NOT NULL REFERENCES source_state(source) ON DELETE CASCADE,
    outcome TEXT NOT NULL CHECK (outcome IN ('found', 'candidate', 'nothing', 'ambiguous', 'failed', 'no_way')),
    record TEXT,
    languages TEXT NOT NULL DEFAULT '',
    shape INTEGER NOT NULL,
    asked_at INTEGER NOT NULL,
    again_at INTEGER NOT NULL,
    attempts INTEGER NOT NULL DEFAULT 0,
    portrait TEXT CHECK (portrait IN ('waiting', 'kept', 'unusable')),
    portrait_again_at INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (connection_id, person_id, source),
    CHECK (outcome NOT IN ('found', 'candidate') OR record IS NOT NULL)
) STRICT, WITHOUT ROWID;
CREATE INDEX person_record_source ON person_record(source);

-- Where a source stands among the sources, so that the first one with a value is the one shown.
ALTER TABLE person_detail ADD COLUMN place INTEGER NOT NULL DEFAULT 0;

-- A source's biography in further languages, as a JSON array. Each has a text, its language and its own credit.
ALTER TABLE person_detail ADD COLUMN translations TEXT;

-- The languages in which somebody opened an author's page here, and when that last happened. Only languages the app is
-- written in are kept, and one that nobody used for 90 days is let go. It doesn't say who the reader was.
CREATE TABLE reader_language (
    language TEXT PRIMARY KEY NOT NULL,
    used_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;
