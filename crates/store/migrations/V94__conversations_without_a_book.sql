-- A chat need not be about a book, so its receipt names none. SQLite can't drop NOT NULL in place, so the table is
-- rebuilt. Nothing refers to it, and every receipt is kept.
CREATE TABLE new_ai_operation (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    id TEXT NOT NULL,
    book_id TEXT REFERENCES library_series(id) ON DELETE CASCADE,
    task TEXT NOT NULL,
    model TEXT NOT NULL,
    destination TEXT NOT NULL,
    state TEXT NOT NULL,
    started_at INTEGER NOT NULL,
    finished_at INTEGER,
    provider TEXT,
    charge TEXT NOT NULL DEFAULT 'none' CHECK (charge IN ('none', 'allowance', 'estimate', 'confirmed', 'unknown')),
    input_units INTEGER,
    output_units INTEGER,
    cost INTEGER,
    currency TEXT,
    reference TEXT,
    reported_model TEXT,
    resolution TEXT CHECK (resolution IN ('not_charged')),
    ceiling INTEGER CHECK (ceiling IS NULL OR ceiling > 0),
    compares TEXT,
    PRIMARY KEY(principal_id,id)
);
INSERT INTO new_ai_operation(principal_id, id, book_id, task, model, destination, state, started_at, finished_at,
    provider, charge, input_units, output_units, cost, currency, reference, reported_model, resolution, ceiling, compares)
SELECT principal_id, id, book_id, task, model, destination, state, started_at, finished_at,
    provider, charge, input_units, output_units, cost, currency, reference, reported_model, resolution, ceiling, compares
FROM ai_operation ORDER BY rowid;
DROP TABLE ai_operation;
ALTER TABLE new_ai_operation RENAME TO ai_operation;
CREATE INDEX ai_operation_history ON ai_operation(principal_id,started_at DESC);
