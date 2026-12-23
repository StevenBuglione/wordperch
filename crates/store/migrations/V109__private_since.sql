-- When a reader last made a book private from AI, in milliseconds. A chat can hold answers written while the AI could
-- still see the book, and those aren't sent on. Whatever writes the policy, the triggers keep the time. A book that
-- was already private counts from this migration.
CREATE TABLE ai_book_hidden (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    book_id TEXT NOT NULL REFERENCES library_series(id) ON DELETE CASCADE,
    since INTEGER NOT NULL,
    PRIMARY KEY (principal_id, book_id)
) WITHOUT ROWID;
INSERT INTO ai_book_hidden
    SELECT principal_id, book_id, CAST(unixepoch('subsec') * 1000 AS INTEGER) FROM ai_book_policy WHERE private = 1;
CREATE TRIGGER ai_book_hidden_new AFTER INSERT ON ai_book_policy WHEN new.private = 1 BEGIN
    INSERT INTO ai_book_hidden VALUES (new.principal_id, new.book_id, CAST(unixepoch('subsec') * 1000 AS INTEGER))
        ON CONFLICT DO UPDATE SET since = excluded.since;
END;
CREATE TRIGGER ai_book_hidden_again AFTER UPDATE OF private ON ai_book_policy
    WHEN new.private = 1 AND old.private = 0 BEGIN
    INSERT INTO ai_book_hidden VALUES (new.principal_id, new.book_id, CAST(unixepoch('subsec') * 1000 AS INTEGER))
        ON CONFLICT DO UPDATE SET since = excluded.since;
END;
-- The books an AI may not know about, under every id they go by: a reader can join two copies of a book into one work,
-- and what they said about either copy holds for both.
CREATE VIEW ai_private_book(principal_id, book_id, since) AS
    WITH chosen AS (
        SELECT p.principal_id, p.book_id, coalesce(a.work_id, p.book_id) AS work_id,
            coalesce(h.since, 9223372036854775807) AS since
        FROM ai_book_policy p LEFT JOIN work_alias a ON a.alias = p.book_id
            LEFT JOIN ai_book_hidden h ON h.principal_id = p.principal_id AND h.book_id = p.book_id
        WHERE p.private = 1
    )
    SELECT principal_id, book_id, since FROM chosen
    UNION SELECT principal_id, work_id, since FROM chosen
    UNION SELECT c.principal_id, a.alias, c.since FROM chosen c JOIN work_alias a ON a.work_id = c.work_id;
