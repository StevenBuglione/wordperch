-- The newest signed block list seen from each source (#316): WordPerch's own, or an added registry's. A list with a lower
-- serial is never accepted, so an old one can't bring a blocked key or version back.
CREATE TABLE plugin_block_list (
    source TEXT PRIMARY KEY,
    serial INTEGER NOT NULL CHECK (serial >= 0),
    body TEXT NOT NULL,
    seen_at INTEGER NOT NULL
) STRICT;
