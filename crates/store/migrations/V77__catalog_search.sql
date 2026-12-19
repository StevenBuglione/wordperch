-- Large libraries stay quick to browse and search (#77).

-- Each book keeps its first writer's name, lowercased, for sorting by author without looking writers up row by row.
-- Sort keys are capped, so a shelf cursor that carries them stays short; titles alike for 80 characters are rare.
ALTER TABLE catalog_book ADD COLUMN author_key TEXT;
UPDATE catalog_book SET author_key = substr((SELECT lower(w.name) FROM catalog_writer w WHERE w.connection_id = catalog_book.connection_id
    AND w.upstream_series = catalog_book.upstream_series AND w.upstream_chapter = catalog_book.upstream_chapter ORDER BY w.position LIMIT 1), 1, 60);
UPDATE catalog_book SET sort_title = substr(sort_title, 1, 80) WHERE length(sort_title) > 80;
CREATE INDEX catalog_book_author ON catalog_book(connection_id, author_key, sort_title);
-- Home's newest series come from the snapshot, newest first.
CREATE INDEX catalog_series_added ON catalog_series(connection_id, added_at);

-- Each series keeps its first book and the writer of most of its books, for the series list.
ALTER TABLE catalog_series ADD COLUMN first_book TEXT;
ALTER TABLE catalog_series ADD COLUMN author TEXT;
UPDATE catalog_series SET
    first_book = (SELECT b.book_id FROM catalog_book b WHERE b.connection_id = catalog_series.connection_id
        AND b.upstream_series = catalog_series.upstream_id ORDER BY b.position LIMIT 1),
    author = (SELECT w.name FROM catalog_writer w WHERE w.connection_id = catalog_series.connection_id
        AND w.upstream_series = catalog_series.upstream_id GROUP BY w.person_id ORDER BY count(*) DESC, min(w.position) LIMIT 1);

-- Search finds a book by its title, its series' name or its writers, ignoring accents, from any word's beginning.
-- The index follows the catalog through these triggers; a book's row is the catalog row's rowid.
CREATE VIRTUAL TABLE catalog_search USING fts5(title, series, writers, tokenize = 'unicode61 remove_diacritics 2', prefix = '2 3');
INSERT INTO catalog_search(rowid, title, series, writers)
SELECT b.rowid, b.title, s.name, COALESCE((SELECT group_concat(w.name, ' ') FROM (SELECT name FROM catalog_writer w
        WHERE w.connection_id = b.connection_id AND w.upstream_series = b.upstream_series AND w.upstream_chapter = b.upstream_chapter
        ORDER BY w.position) w), '')
FROM catalog_book b JOIN catalog_series s ON s.connection_id = b.connection_id AND s.upstream_id = b.upstream_series;

CREATE TRIGGER catalog_search_book_added AFTER INSERT ON catalog_book BEGIN
    INSERT INTO catalog_search(rowid, title, series, writers) VALUES (new.rowid, new.title,
        (SELECT name FROM catalog_series WHERE connection_id = new.connection_id AND upstream_id = new.upstream_series), '');
END;
CREATE TRIGGER catalog_search_book_removed AFTER DELETE ON catalog_book BEGIN
    DELETE FROM catalog_search WHERE rowid = old.rowid;
END;
CREATE TRIGGER catalog_search_book_renamed AFTER UPDATE OF title ON catalog_book WHEN old.title IS NOT new.title BEGIN
    UPDATE catalog_search SET title = new.title WHERE rowid = new.rowid;
END;
CREATE TRIGGER catalog_search_series_renamed AFTER UPDATE OF name ON catalog_series WHEN old.name IS NOT new.name BEGIN
    UPDATE catalog_search SET series = new.name WHERE rowid IN
        (SELECT rowid FROM catalog_book WHERE connection_id = new.connection_id AND upstream_series = new.upstream_id);
END;
-- A sync stores a book's writers just after the book.
CREATE TRIGGER catalog_search_writer_added AFTER INSERT ON catalog_writer BEGIN
    UPDATE catalog_search SET writers = trim(writers || ' ' || new.name) WHERE rowid =
        (SELECT rowid FROM catalog_book WHERE connection_id = new.connection_id AND upstream_series = new.upstream_series AND upstream_chapter = new.upstream_chapter);
    UPDATE catalog_book SET author_key = substr(lower(new.name), 1, 60) WHERE new.position = 0
        AND connection_id = new.connection_id AND upstream_series = new.upstream_series AND upstream_chapter = new.upstream_chapter;
END;
