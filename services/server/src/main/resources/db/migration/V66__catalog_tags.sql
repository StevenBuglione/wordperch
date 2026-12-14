-- A book's tags from the library's metadata (#99), such as "Winter" or "Cozy", for Home's seasonal and themed rows.
-- Catalog FORMAT 6 reads every series again on the next sync, which fills them in.
ALTER TABLE catalog_book ADD COLUMN tags TEXT NOT NULL DEFAULT '[]';
