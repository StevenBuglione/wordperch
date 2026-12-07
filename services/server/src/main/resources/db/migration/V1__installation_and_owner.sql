CREATE TABLE installation (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    id TEXT NOT NULL UNIQUE,
    owner TEXT
);

CREATE TABLE bootstrap_challenge (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1) REFERENCES installation(singleton),
    verifier BLOB NOT NULL,
    expiry INTEGER NOT NULL,
    attempts INTEGER NOT NULL CHECK (attempts >= 0),
    recovery INTEGER NOT NULL CHECK (recovery IN (0, 1))
);

CREATE TABLE admin_session (
    verifier BLOB PRIMARY KEY,
    expiry INTEGER NOT NULL
);

CREATE TABLE installation_audit (
    id INTEGER PRIMARY KEY,
    action TEXT NOT NULL,
    occurred_at INTEGER NOT NULL
);
