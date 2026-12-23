CREATE TABLE record (
    id INTEGER PRIMARY KEY,
    level INTEGER NOT NULL,
    at INTEGER NOT NULL,
    kind TEXT NOT NULL,
    severity TEXT NOT NULL,
    took INTEGER,
    trace TEXT,
    span TEXT,
    parent TEXT,
    reader TEXT,
    device TEXT,
    thread TEXT,
    book TEXT,
    trouble INTEGER NOT NULL,
    what TEXT,
    reason TEXT,
    fields TEXT NOT NULL,
    bytes INTEGER NOT NULL
);
CREATE INDEX record_age ON record(level, at);
CREATE INDEX record_reader ON record(reader) WHERE reader IS NOT NULL;
CREATE INDEX record_trouble ON record(at) WHERE trouble = 1;
CREATE TABLE timing (
    hour INTEGER NOT NULL,
    metric TEXT NOT NULL,
    what TEXT NOT NULL,
    result TEXT NOT NULL,
    count INTEGER NOT NULL,
    micros INTEGER NOT NULL,
    longest INTEGER NOT NULL,
    cells TEXT NOT NULL,
    PRIMARY KEY (hour, metric, what, result)
) WITHOUT ROWID;
CREATE TABLE gauge (
    hour INTEGER NOT NULL,
    name TEXT NOT NULL,
    latest INTEGER NOT NULL,
    highest INTEGER NOT NULL,
    PRIMARY KEY (hour, name)
) WITHOUT ROWID;
CREATE TABLE batch (
    device TEXT NOT NULL,
    id TEXT NOT NULL,
    at INTEGER NOT NULL,
    entries INTEGER NOT NULL,
    PRIMARY KEY (device, id)
) WITHOUT ROWID;
