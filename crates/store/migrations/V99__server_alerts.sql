-- What the server's owner needs to know about (#317): one row while a problem lasts, removed when it ends. The row
-- also remembers that the owner was told, so a problem is announced once.
CREATE TABLE server_alert (
    kind TEXT NOT NULL,
    -- What it is about, within its kind: a library's ID, a plugin's ID, a version. Empty when there is only one.
    subject TEXT NOT NULL,
    -- That subject's name for people, or empty.
    name TEXT NOT NULL,
    since INTEGER NOT NULL,
    -- "Not now": hidden until then.
    snoozed_until INTEGER,
    PRIMARY KEY (kind, subject)
) STRICT;

-- The newest published WordPerch, as last asked. A null version means none has been published.
CREATE TABLE server_release (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    version TEXT,
    notes_url TEXT,
    checked_at INTEGER NOT NULL
) STRICT;
