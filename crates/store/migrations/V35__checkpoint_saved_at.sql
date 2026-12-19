-- When each reading position was last saved, in Unix seconds, so a position saved here can be
-- weighed against the one Kavita's own reader saved. Positions saved before this have 0.
ALTER TABLE reading_checkpoint ADD COLUMN saved_at INTEGER NOT NULL DEFAULT 0;
