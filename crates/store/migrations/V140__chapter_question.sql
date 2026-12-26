-- A quiet question about a finished chapter (#385), written along with the reader's notes. Times are in milliseconds.
-- 'place' is where the reader was when it was written: it is offered only from there on. 'source' is the passage it is
-- about, by section, start and end, without the words. 'choices' is JSON: two of {"text", "thought"}.
-- 'shown_by' is the request that said it was on screen, so that a repeat doesn't count.
-- 'passed_by' marks three in a row without an answer, once they have turned the questions off.
CREATE TABLE notebook_question (
    id TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    book_id TEXT NOT NULL,
    chapter INTEGER NOT NULL,
    text TEXT NOT NULL,
    choices TEXT NOT NULL,
    source TEXT NOT NULL,
    place TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    shown_at INTEGER,
    shown_by TEXT,
    passed_by INTEGER NOT NULL DEFAULT 0 CHECK (passed_by IN (0, 1)),
    answer INTEGER CHECK (answer IN (0, 1)),
    answered_at INTEGER,
    CHECK ((answer IS NULL) = (answered_at IS NULL)),
    UNIQUE (principal_id, book_id, chapter)
) STRICT;

-- What the book says since about an answered question: shown once, like the question itself.
CREATE TABLE notebook_question_settled (
    question_id TEXT PRIMARY KEY REFERENCES notebook_question(id) ON DELETE CASCADE,
    text TEXT NOT NULL,
    source TEXT NOT NULL,
    place TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    shown_at INTEGER,
    shown_by TEXT
) STRICT;
