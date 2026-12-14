-- A comparison's receipt names the receipt of the answer it was compared with (#67), so a reader's activity shows
-- the two together. The first answer is reused, never asked again: only the second request has a receipt of its own.
ALTER TABLE ai_operation ADD COLUMN compares TEXT;
