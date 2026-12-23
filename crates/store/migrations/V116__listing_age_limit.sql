-- The age limit a reader's account had when their library was last listed. The library decides which series an account
-- with a limit may see, by its own rule, so what it listed for that account is the answer, and holds for that limit only.
-- Empty when the account had no limit, and for a listing made before this migration, which is made again.
ALTER TABLE catalog_sync ADD COLUMN age_rating INTEGER;
ALTER TABLE catalog_sync ADD COLUMN include_unrated INTEGER;
