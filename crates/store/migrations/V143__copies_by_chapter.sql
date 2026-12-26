-- A copy by its library's own number for the book, in any library. V142's index held only folder copies, chosen by a
-- fixed connection. SQLite then planned every query that binds a connection again each time it ran (#127).
DROP INDEX library_copy_native;
CREATE INDEX library_copy_chapter ON library_copy(upstream_chapter, connection_id);
