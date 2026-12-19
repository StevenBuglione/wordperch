-- Matching the same book across libraries (#187). See docs/v2.0/platform/library-identity.md.
-- Each catalog entry keeps its ISBN as one checked ISBN-13 (an ISBN-10 converted, a wrong check digit dropped), so a new
-- copy finds the work that already has it with one indexed lookup. The server fills it for entries stored before this.
ALTER TABLE catalog_book ADD COLUMN isbn13 TEXT CHECK (isbn13 IS NULL OR (length(isbn13) = 13 AND isbn13 NOT GLOB '*[^0-9]*'));
CREATE INDEX catalog_book_isbn13 ON catalog_book(isbn13) WHERE isbn13 IS NOT NULL;
