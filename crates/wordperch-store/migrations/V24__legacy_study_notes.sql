ALTER TABLE saved_study_note ADD COLUMN original_reflection TEXT NOT NULL DEFAULT '';
CREATE TABLE legacy_note_receipt (
    operation TEXT PRIMARY KEY,
    review BLOB NOT NULL,
    note_id TEXT NOT NULL REFERENCES saved_study_note(id),
    history_json TEXT NOT NULL
);
