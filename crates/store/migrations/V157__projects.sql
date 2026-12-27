-- A few books and the chats about them that understand each other (#324).

-- 1. A project: a name, one optional sentence about its goal, and its books in the reader's order. book_title is what
-- the book was called when it was added, for a book the reader can no longer open. closed_at is when a turn first
-- found the book closed to the reader; what was said by then may tell of it and isn't given to a model meanwhile.
CREATE TABLE ai_project (
    id TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    goal TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE INDEX ai_project_reader ON ai_project(principal_id, updated_at);
CREATE TABLE ai_project_book (
    project_id TEXT NOT NULL REFERENCES ai_project(id) ON DELETE CASCADE,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    book_id TEXT NOT NULL,
    book_title TEXT NOT NULL DEFAULT '',
    position INTEGER NOT NULL,
    closed_at INTEGER,
    PRIMARY KEY (project_id, book_id)
) WITHOUT ROWID;
CREATE INDEX ai_project_book_reader ON ai_project_book(principal_id, book_id);

-- 2. A chat is in one place at a time: its project when it has one, else its book. It keeps its book in a project, so
-- it can go back.
ALTER TABLE ai_thread ADD COLUMN project_id TEXT REFERENCES ai_project(id) ON DELETE SET NULL;
CREATE INDEX ai_thread_project ON ai_thread(project_id, updated_at);

-- 3. The other books a chat could draw on, and since when. A row stays when the book or the chat leaves the project,
-- because what was said meanwhile still depends on that book.
CREATE TABLE ai_chat_book (
    thread_id TEXT NOT NULL REFERENCES ai_thread(id) ON DELETE CASCADE,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    book_id TEXT NOT NULL,
    since INTEGER NOT NULL,
    PRIMARY KEY (thread_id, book_id)
) WITHOUT ROWID;
CREATE INDEX ai_chat_book_reader ON ai_chat_book(principal_id, book_id);

-- 4. A place names its book, so something with a place in several books is shown only while the reader is that far in
-- every one of them.
ALTER TABLE ai_place ADD COLUMN book_id TEXT NOT NULL DEFAULT '';
UPDATE ai_place SET book_id = coalesce((SELECT t.book_id FROM ai_message m JOIN ai_thread t ON t.id = m.thread_id
    WHERE m.id = ai_place.subject_id), '') WHERE subject = 'message';
UPDATE ai_place SET book_id = coalesce((SELECT t.book_id FROM ai_thread t WHERE t.id = ai_place.subject_id), '')
    WHERE subject = 'title';
UPDATE ai_place SET book_id = coalesce((SELECT k.space_id FROM ai_memory k WHERE k.id = ai_place.subject_id), '')
    WHERE subject = 'item';

-- 5. A project keeps what its chats settled, and what the reader forgot of it stays forgotten. What an item was
-- learned from waits in a table of its own meanwhile, because dropping ai_memory takes the rows that refer to it along.
CREATE TABLE new_ai_memory (
    id TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    space TEXT NOT NULL CHECK (space IN ('book','project')),
    space_id TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('interest','view','question','settled')),
    text TEXT NOT NULL,
    learned TEXT NOT NULL,
    by_reader INTEGER NOT NULL DEFAULT 0 CHECK (by_reader IN (0,1)),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
INSERT INTO new_ai_memory(rowid, id, principal_id, space, space_id, kind, text, learned, by_reader, created_at, updated_at)
SELECT rowid, id, principal_id, space, space_id, kind, text, learned, by_reader, created_at, updated_at FROM ai_memory;
CREATE TABLE waiting_ai_memory_source AS SELECT memory_id, message_id FROM ai_memory_source;
DROP TABLE ai_memory_source;
DROP TRIGGER ai_forgotten_item;
DROP TRIGGER ai_forgotten_message;
DROP TRIGGER ai_forgotten_book;
DROP TRIGGER ai_memory_gone;
DROP TABLE ai_memory;
ALTER TABLE new_ai_memory RENAME TO ai_memory;
CREATE TABLE ai_memory_source (
    memory_id TEXT NOT NULL REFERENCES ai_memory(id) ON DELETE CASCADE,
    message_id TEXT NOT NULL REFERENCES ai_message(id) ON DELETE CASCADE,
    PRIMARY KEY (memory_id, message_id)
) WITHOUT ROWID;
INSERT INTO ai_memory_source SELECT memory_id, message_id FROM waiting_ai_memory_source;
DROP TABLE waiting_ai_memory_source;
CREATE INDEX ai_memory_source_message ON ai_memory_source(message_id);
CREATE INDEX ai_memory_space ON ai_memory(principal_id, space, space_id, updated_at);
CREATE TRIGGER ai_memory_gone AFTER DELETE ON ai_memory BEGIN
    DELETE FROM ai_place WHERE subject = 'item' AND subject_id = old.id;
END;
CREATE TRIGGER ai_memory_source_gone AFTER DELETE ON ai_memory_source BEGIN
    DELETE FROM ai_memory WHERE id = old.memory_id
        AND NOT EXISTS (SELECT 1 FROM ai_memory_source s WHERE s.memory_id = old.memory_id);
END;

CREATE TABLE new_ai_forgotten (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    subject TEXT NOT NULL CHECK (subject IN ('item','message','book','project')),
    subject_id TEXT NOT NULL,
    forgotten_at INTEGER NOT NULL,
    PRIMARY KEY (principal_id, subject, subject_id)
) WITHOUT ROWID;
INSERT INTO new_ai_forgotten SELECT principal_id, subject, subject_id, forgotten_at FROM ai_forgotten;
DROP TABLE ai_forgotten;
ALTER TABLE new_ai_forgotten RENAME TO ai_forgotten;
CREATE TRIGGER ai_forgotten_item AFTER INSERT ON ai_forgotten WHEN new.subject = 'item' BEGIN
    DELETE FROM ai_memory WHERE id = new.subject_id AND principal_id = new.principal_id;
END;
CREATE TRIGGER ai_forgotten_message AFTER INSERT ON ai_forgotten WHEN new.subject = 'message' BEGIN
    UPDATE ai_message SET kept_out = 1 WHERE id = new.subject_id AND principal_id = new.principal_id;
END;
CREATE TRIGGER ai_forgotten_book AFTER INSERT ON ai_forgotten WHEN new.subject = 'book' BEGIN
    DELETE FROM ai_memory WHERE principal_id = new.principal_id AND space = 'book' AND space_id = new.subject_id
        AND created_at <= new.forgotten_at;
    UPDATE ai_message SET kept_out = 1 WHERE created_at <= new.forgotten_at AND thread_id IN (
        SELECT id FROM ai_thread WHERE principal_id = new.principal_id AND book_id = new.subject_id
            AND project_id IS NULL);
END;
CREATE TRIGGER ai_forgotten_project AFTER INSERT ON ai_forgotten WHEN new.subject = 'project' BEGIN
    DELETE FROM ai_memory WHERE principal_id = new.principal_id AND space = 'project' AND space_id = new.subject_id
        AND created_at <= new.forgotten_at;
    UPDATE ai_message SET kept_out = 1 WHERE created_at <= new.forgotten_at AND thread_id IN (
        SELECT id FROM ai_thread WHERE principal_id = new.principal_id AND project_id = new.subject_id);
END;
