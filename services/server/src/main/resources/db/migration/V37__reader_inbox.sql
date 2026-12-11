-- When the admin last changed a reader's message, so the reader's Inbox can say it was answered.
ALTER TABLE reader_feedback ADD COLUMN updated_at INTEGER;
