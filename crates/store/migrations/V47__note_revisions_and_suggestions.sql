-- Every change to a reader's note is a numbered revision they can look back on and restore (F-14).
ALTER TABLE reader_note ADD COLUMN revision INTEGER NOT NULL DEFAULT 1;
CREATE TABLE reader_note_revision (
    note_id TEXT NOT NULL,
    revision INTEGER NOT NULL,
    principal_id TEXT NOT NULL,
    edition_id TEXT NOT NULL,
    href TEXT NOT NULL,
    start_offset INTEGER NOT NULL,
    end_offset INTEGER NOT NULL,
    quote TEXT NOT NULL,
    body TEXT NOT NULL,
    chapter INTEGER,
    -- created, edit, restore, merge, tag, file, place, or several joined by '+'.
    reason TEXT NOT NULL,
    -- The note a merge took in at this revision, whole, so restoring an earlier revision brings it back.
    absorbed TEXT,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (note_id, revision)
);
CREATE INDEX reader_note_revision_reader ON reader_note_revision(principal_id);
-- A note merged into another: a device that sends it again gets the note it became.
CREATE TABLE reader_note_absorbed (
    id TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL,
    into_id TEXT NOT NULL
);
-- Changes WordPerch suggests to the notebook: merge two notes, add a tag, or file a note under its chapter.
-- The id comes from the evidence (the notes and their revisions), so a skipped suggestion stays skipped until a note changes.
CREATE TABLE note_suggestion (
    id TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL,
    kind TEXT NOT NULL,
    note_id TEXT NOT NULL,
    other_id TEXT,
    value TEXT,
    status TEXT NOT NULL DEFAULT 'open',
    created_at INTEGER NOT NULL,
    decided_at INTEGER
);
CREATE INDEX note_suggestion_reader ON note_suggestion(principal_id, status);
-- One Accept all, sent again after a lost reply, returns what it did the first time.
CREATE TABLE note_operation (
    principal_id TEXT NOT NULL,
    operation_id TEXT NOT NULL,
    result TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (principal_id, operation_id)
);
