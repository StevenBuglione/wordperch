-- Whether the reader agreed after being told that a live talk's words are saved in their chat. Earlier agreements were
-- given when nothing was saved, so those readers are asked again. Audio is never saved.
ALTER TABLE voice_consent ADD COLUMN saves INTEGER NOT NULL DEFAULT 0 CHECK (saves IN (0, 1));
