-- A notebook of pages made of blocks (#327). Highlights and notes stay in reader_note: a page only points to them.
-- Times are in milliseconds. revision goes up with every change to the page, and an undo is one too. The *_change
-- columns name the change whose result a part of the page still is. Undoing a change touches only the parts that name
-- it, so later edits stay. title_places and places are JSON lists of {book, edition, section, offset}: the furthest place
-- in each book those words depend on, counted as in ai_place. A model is only given them once the reader is there.
-- chapter is the earliest one its blocks were made from. A deleted page can be brought back until it is purged.
CREATE TABLE notebook_page (
    row INTEGER PRIMARY KEY,
    id TEXT NOT NULL UNIQUE,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    book_id TEXT,
    kind TEXT NOT NULL CHECK (kind IN ('page','idea','person','question','story','book')),
    author TEXT NOT NULL CHECK (author IN ('reader','agent')),
    title TEXT NOT NULL,
    title_by TEXT NOT NULL CHECK (title_by IN ('reader','agent')),
    title_places TEXT,
    title_revision INTEGER NOT NULL,
    title_change TEXT NOT NULL,
    layout TEXT NOT NULL,
    layout_by TEXT NOT NULL CHECK (layout_by IN ('reader','agent')),
    layout_change TEXT NOT NULL,
    chapter INTEGER,
    revision INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    deleted_at INTEGER,
    state_change TEXT NOT NULL
);
CREATE INDEX notebook_page_recent ON notebook_page(principal_id, updated_at, id) WHERE deleted_at IS NULL;
CREATE INDEX notebook_page_book ON notebook_page(principal_id, book_id, updated_at, id) WHERE deleted_at IS NULL;
CREATE INDEX notebook_page_deleted ON notebook_page(deleted_at) WHERE deleted_at IS NOT NULL;

-- sort is a text key: a block moves between two others without touching them. kind is open, so a page keeps a block a
-- newer app made. text always holds the words, whatever the kind. fields, spans, sources and places are JSON or NULL.
CREATE TABLE notebook_block (
    row INTEGER PRIMARY KEY,
    page_id TEXT NOT NULL REFERENCES notebook_page(id) ON DELETE CASCADE,
    id TEXT NOT NULL,
    sort TEXT NOT NULL,
    kind TEXT NOT NULL,
    text TEXT NOT NULL,
    depth INTEGER NOT NULL DEFAULT 0,
    fields TEXT,
    spans TEXT,
    sources TEXT,
    author TEXT NOT NULL CHECK (author IN ('reader','agent')),
    places TEXT,
    revision INTEGER NOT NULL,
    content_change TEXT NOT NULL,
    order_change TEXT NOT NULL,
    UNIQUE (page_id, id)
);
CREATE INDEX notebook_block_order ON notebook_block(page_id, sort, id);
CREATE INDEX notebook_block_prompt ON notebook_block(page_id) WHERE kind = 'prompt';

-- Worked out from a block's fields, spans and sources each time it is written.
CREATE TABLE notebook_link (
    page_id TEXT NOT NULL,
    block_id TEXT NOT NULL,
    target_id TEXT NOT NULL,
    PRIMARY KEY (page_id, block_id, target_id),
    FOREIGN KEY (page_id, block_id) REFERENCES notebook_block(page_id, id) ON DELETE CASCADE
) WITHOUT ROWID;
CREATE INDEX notebook_link_target ON notebook_link(target_id);

CREATE TABLE notebook_source (
    page_id TEXT NOT NULL,
    block_id TEXT NOT NULL,
    position INTEGER NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('note','message','passage')),
    source_id TEXT,
    chapter INTEGER,
    PRIMARY KEY (page_id, block_id, position),
    FOREIGN KEY (page_id, block_id) REFERENCES notebook_block(page_id, id) ON DELETE CASCADE
) WITHOUT ROWID;
CREATE INDEX notebook_source_used ON notebook_source(source_id) WHERE source_id IS NOT NULL;

-- One change, whole: undone on every page it touched or not at all. request is a digest of what was asked, so the same
-- operation id can't stand for something else. did counts what it did and kept names what an undo left alone, both JSON.
CREATE TABLE notebook_change (
    id TEXT PRIMARY KEY,
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    operation TEXT NOT NULL,
    request TEXT NOT NULL,
    origin TEXT NOT NULL CHECK (origin IN ('reader','talk','chat','tidy')),
    summary TEXT,
    notice TEXT,
    did TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    undone_at INTEGER,
    kept TEXT,
    UNIQUE (principal_id, operation)
);
CREATE INDEX notebook_change_notice ON notebook_change(principal_id, created_at)
    WHERE notice IS NOT NULL AND undone_at IS NULL;

-- before is how to undo it on one page: what each part it touched was before, as JSON. position keeps the pages in the
-- order they were given.
CREATE TABLE notebook_change_page (
    change_id TEXT NOT NULL REFERENCES notebook_change(id) ON DELETE CASCADE,
    page_id TEXT NOT NULL REFERENCES notebook_page(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    revision INTEGER NOT NULL,
    before TEXT NOT NULL,
    PRIMARY KEY (change_id, page_id)
) WITHOUT ROWID;
CREATE INDEX notebook_change_page_history ON notebook_change_page(page_id, revision);
CREATE TRIGGER notebook_change_page_gone AFTER DELETE ON notebook_change_page BEGIN
    DELETE FROM notebook_change WHERE id = old.change_id
        AND NOT EXISTS (SELECT 1 FROM notebook_change_page p WHERE p.change_id = old.change_id);
END;

-- Search for any three letters or more in a row, as in chats. row is a declared key, so VACUUM keeps the numbers.
CREATE VIRTUAL TABLE notebook_page_search USING fts5(title, content = 'notebook_page', content_rowid = 'row',
    tokenize = 'trigram');
CREATE TRIGGER notebook_page_search_added AFTER INSERT ON notebook_page BEGIN
    INSERT INTO notebook_page_search(rowid, title) VALUES (new.row, new.title);
END;
CREATE TRIGGER notebook_page_search_changed AFTER UPDATE OF title ON notebook_page BEGIN
    INSERT INTO notebook_page_search(notebook_page_search, rowid, title) VALUES ('delete', old.row, old.title);
    INSERT INTO notebook_page_search(rowid, title) VALUES (new.row, new.title);
END;
CREATE TRIGGER notebook_page_search_gone AFTER DELETE ON notebook_page BEGIN
    INSERT INTO notebook_page_search(notebook_page_search, rowid, title) VALUES ('delete', old.row, old.title);
END;
CREATE VIRTUAL TABLE notebook_block_search USING fts5(text, content = 'notebook_block', content_rowid = 'row',
    tokenize = 'trigram');
CREATE TRIGGER notebook_block_search_added AFTER INSERT ON notebook_block BEGIN
    INSERT INTO notebook_block_search(rowid, text) VALUES (new.row, new.text);
END;
CREATE TRIGGER notebook_block_search_changed AFTER UPDATE OF text ON notebook_block BEGIN
    INSERT INTO notebook_block_search(notebook_block_search, rowid, text) VALUES ('delete', old.row, old.text);
    INSERT INTO notebook_block_search(rowid, text) VALUES (new.row, new.text);
END;
CREATE TRIGGER notebook_block_search_gone AFTER DELETE ON notebook_block BEGIN
    INSERT INTO notebook_block_search(notebook_block_search, rowid, text) VALUES ('delete', old.row, old.text);
END;
