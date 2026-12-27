-- How often the reading helper failed on an audio file as it is now, apart from a file it read and found unreadable.
-- `tried` is the stamp of the file it failed on, which is another than `stamp` while the last good reading is kept.
ALTER TABLE audiobook_file ADD COLUMN tried TEXT;
ALTER TABLE audiobook_file ADD COLUMN tries INTEGER NOT NULL DEFAULT 0 CHECK (tries >= 0);
ALTER TABLE audiobook_file ADD COLUMN tried_at INTEGER;

-- Until now both were kept alike, so each file that couldn't be read is tried again.
UPDATE audiobook_file SET tried=stamp,tries=1,tried_at=0 WHERE told IS NULL;
