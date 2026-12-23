-- Every chat about a book understands the others (#323).

-- The furthest place each thing depends on, so nothing past the reader's current place is shown or told to a model.
-- subject is 'message' (an ai_message), 'title' (an ai_thread's name) or 'item' (an ai_memory). section is the
-- index of the section in the edition's reading order and utf16_offset a place in its text; one past the last section
-- means the whole book, and NULL a place that can't be matched in that edition. own marks the edition a place was
-- recorded in; the others are worked out from it. A project's message can have a row for each book it draws on (#324).
CREATE TABLE ai_place (
    subject TEXT NOT NULL CHECK (subject IN ('message','title','item')),
    subject_id TEXT NOT NULL,
    edition_id TEXT NOT NULL REFERENCES reading_edition(id) ON DELETE CASCADE,
    section INTEGER,
    utf16_offset INTEGER NOT NULL DEFAULT 0,
    own INTEGER NOT NULL DEFAULT 0 CHECK (own IN (0,1)),
    PRIMARY KEY (subject, subject_id, edition_id)
) WITHOUT ROWID;
CREATE INDEX ai_place_edition ON ai_place(edition_id);

-- What the chats of a space have settled about the reader's reading: one plain sentence each. learned is the sentence
-- as it was first kept, so the reader's own wording (by_reader) isn't undone by the same thing being said again.
CREATE TABLE ai_memory (
    id TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    space TEXT NOT NULL CHECK (space IN ('book')),
    space_id TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('interest','view','question','settled')),
    text TEXT NOT NULL,
    learned TEXT NOT NULL,
    by_reader INTEGER NOT NULL DEFAULT 0 CHECK (by_reader IN (0,1)),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE INDEX ai_memory_space ON ai_memory(principal_id, space, space_id, updated_at);

-- The reader's messages an item was learned from. An item goes with the last of them.
CREATE TABLE ai_memory_source (
    memory_id TEXT NOT NULL REFERENCES ai_memory(id) ON DELETE CASCADE,
    message_id TEXT NOT NULL REFERENCES ai_message(id) ON DELETE CASCADE,
    PRIMARY KEY (memory_id, message_id)
) WITHOUT ROWID;
CREATE INDEX ai_memory_source_message ON ai_memory_source(message_id);
CREATE TRIGGER ai_memory_source_gone AFTER DELETE ON ai_memory_source BEGIN
    DELETE FROM ai_memory WHERE id = old.memory_id
        AND NOT EXISTS (SELECT 1 FROM ai_memory_source s WHERE s.memory_id = old.memory_id);
END;

-- A message something was forgotten from: no other chat reads it, and its chat isn't learned from again.
ALTER TABLE ai_message ADD COLUMN kept_out INTEGER NOT NULL DEFAULT 0;

-- What the reader forgot, by id and never by its words, so restoring an older backup forgets it again: an 'item', a
-- 'message' kept out, or everything a 'book' had taught by then. Adding a row does the forgetting.
CREATE TABLE ai_forgotten (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    subject TEXT NOT NULL CHECK (subject IN ('item','message','book')),
    subject_id TEXT NOT NULL,
    forgotten_at INTEGER NOT NULL,
    PRIMARY KEY (principal_id, subject, subject_id)
) WITHOUT ROWID;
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
        SELECT id FROM ai_thread WHERE principal_id = new.principal_id AND book_id = new.subject_id);
END;
CREATE INDEX ai_thread_book ON ai_thread(principal_id, book_id, updated_at);

-- Search in what was said: any three letters or more in a row, as the earlier search by LIKE found them.
CREATE VIRTUAL TABLE ai_message_search USING fts5(text, content = 'ai_message', tokenize = 'trigram');
INSERT INTO ai_message_search(ai_message_search) VALUES ('rebuild');
CREATE TRIGGER ai_message_search_added AFTER INSERT ON ai_message BEGIN
    INSERT INTO ai_message_search(rowid, text) VALUES (new.rowid, new.text);
END;
CREATE TRIGGER ai_message_search_changed AFTER UPDATE OF text ON ai_message BEGIN
    INSERT INTO ai_message_search(ai_message_search, rowid, text) VALUES ('delete', old.rowid, old.text);
    INSERT INTO ai_message_search(rowid, text) VALUES (new.rowid, new.text);
END;

-- Places, search and items leave with what they belong to.
CREATE TRIGGER ai_message_gone AFTER DELETE ON ai_message BEGIN
    INSERT INTO ai_message_search(ai_message_search, rowid, text) VALUES ('delete', old.rowid, old.text);
    DELETE FROM ai_place WHERE subject = 'message' AND subject_id = old.id;
END;
CREATE TRIGGER ai_thread_gone AFTER DELETE ON ai_thread BEGIN
    DELETE FROM ai_place WHERE subject = 'title' AND subject_id = old.id;
END;
CREATE TRIGGER ai_memory_gone AFTER DELETE ON ai_memory BEGIN
    DELETE FROM ai_place WHERE subject = 'item' AND subject_id = old.id;
END;
