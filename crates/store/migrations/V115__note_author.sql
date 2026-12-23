-- The name the reader gave the AI agent that added a note. NULL is a note the reader wrote.
-- It is copied from the agent's token when the note is made, so it survives the token being revoked or removed.
ALTER TABLE reader_note ADD COLUMN author TEXT;
