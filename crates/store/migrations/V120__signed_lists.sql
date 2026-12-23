-- The newest signed lists this server has taken (#313), so an older one can't be served to it again: each registry's
-- catalog, and WordPerch's block list. The key is kept so a list signed by a replaced or blocked key gives way to one
-- signed by the key that took over, whatever its number.
CREATE TABLE plugin_signed_list (
    kind TEXT NOT NULL CHECK (kind IN ('CATALOG', 'BLOCKED')),
    source TEXT NOT NULL,
    serial INTEGER NOT NULL CHECK (serial >= 0),
    digest TEXT NOT NULL,
    key_id TEXT NOT NULL,
    seen_at INTEGER NOT NULL,
    PRIMARY KEY (kind, source)
) STRICT;
