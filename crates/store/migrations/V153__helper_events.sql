-- What a reader's helpers wait for (#422). A running helper has a row here for each of its rules that starts when
-- something happens, such as a finished book. Paused and stopped ones have none, so nothing piles up for them.
CREATE TABLE helper_waits (
    helper_id TEXT NOT NULL REFERENCES helper(id) ON DELETE CASCADE,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    rule TEXT NOT NULL,
    kind TEXT NOT NULL,
    PRIMARY KEY (helper_id, rule, kind)
) STRICT;
CREATE INDEX helper_waits_kind ON helper_waits(kind, principal_id);

-- What happened and still has to be told to a helper. Written with the reader's change, gone once the helper ran. It names
-- things and holds none of their words. The same thing is told to a rule once, however often it is saved.
CREATE TABLE helper_event (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    helper_id TEXT NOT NULL REFERENCES helper(id) ON DELETE CASCADE,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    rule TEXT NOT NULL,
    kind TEXT NOT NULL,
    subject TEXT NOT NULL,
    book_id TEXT NOT NULL,
    at INTEGER NOT NULL,
    look_at INTEGER NOT NULL,
    UNIQUE (helper_id, rule, kind, subject)
) STRICT;
CREATE INDEX helper_event_look ON helper_event(look_at);
CREATE INDEX helper_event_book ON helper_event(principal_id, book_id);

-- The books a run put in a reader's own collection, for taking them out again. Books that were already there aren't here.
CREATE TABLE helper_run_shelf (
    run_id TEXT NOT NULL REFERENCES helper_run(id) ON DELETE CASCADE,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    shelf_id TEXT NOT NULL REFERENCES reader_shelf(id) ON DELETE CASCADE,
    book_id TEXT NOT NULL,
    PRIMARY KEY (run_id, shelf_id, book_id)
) STRICT;
CREATE INDEX helper_run_shelf_book ON helper_run_shelf(principal_id, book_id);
CREATE INDEX helper_run_shelf_shelf ON helper_run_shelf(shelf_id);
