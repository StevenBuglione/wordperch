-- What an admin corrected in the chapters of a recording (#127), in the order it was done. The audio files are never
-- changed, and `audiobook_chapter` keeps what they say, so taking back the last step brings back what was there.
CREATE TABLE audiobook_chapter_correction (
    recording_id TEXT NOT NULL REFERENCES audiobook_recording(id) ON DELETE CASCADE,
    step INTEGER NOT NULL CHECK (step > 0),
    -- The content of the file and which of its chapters, so that a correction follows a file that is renamed or moved.
    mark TEXT NOT NULL,
    nth INTEGER NOT NULL CHECK (nth >= 0),
    -- A new title, a new start, or neither for a chapter that was removed.
    title TEXT,
    start_ms INTEGER CHECK (start_ms > 0),
    corrected_at INTEGER NOT NULL,
    PRIMARY KEY (recording_id, step),
    CHECK (title IS NULL OR start_ms IS NULL)
) STRICT, WITHOUT ROWID;
