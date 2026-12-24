-- Accounts that turned development mode on, and when it ends by itself, in milliseconds. While it lasts the server
-- also records what that account reads, asks and is told, in a file of its own beside this database.
CREATE TABLE development_mode (
    principal_id TEXT PRIMARY KEY REFERENCES library_reader(id) ON DELETE CASCADE,
    since INTEGER NOT NULL,
    until INTEGER NOT NULL CHECK (until > since)
) WITHOUT ROWID;
-- The collector the server's owner entered. Without a row nothing is sent anywhere. The key is sealed.
CREATE TABLE telemetry_collector (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    address TEXT NOT NULL,
    sealed_key BLOB,
    since INTEGER NOT NULL
);
