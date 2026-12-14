-- How many books each series has in all, as its library's metadata says (#136): a comic's ComicInfo Count, through
-- Kavita. Read when a reader opens the series, and again once the series changes or a week has passed.
ALTER TABLE catalog_series ADD COLUMN total_count INTEGER CHECK (total_count IS NULL OR total_count BETWEEN 1 AND 100000);
-- The series' changed_at when the count was read, and when that was (epoch seconds); NULL until it has been read.
ALTER TABLE catalog_series ADD COLUMN total_for TEXT;
ALTER TABLE catalog_series ADD COLUMN total_checked_at INTEGER;
