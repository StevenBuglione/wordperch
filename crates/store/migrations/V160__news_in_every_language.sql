-- What a kept inbox message is about, so it can be read in the language somebody uses now. The title and body stay as they
-- were written: a message without facts shows them, and so does a server that went back to an older version.
ALTER TABLE reader_inbox_item ADD COLUMN facts TEXT;

-- The language the app on this device was in when it last registered. Without one, notifications come in English.
ALTER TABLE push_device ADD COLUMN language TEXT;
