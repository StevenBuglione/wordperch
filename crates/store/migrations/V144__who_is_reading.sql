-- Several people can use one TV. Each has their own row here, made when they said yes on their own phone. 'ask_first'
-- is their wish to be asked on that phone before the TV shows their things again. While such a row rests, its key is in
-- 'resting' and 'verifier' holds one that nothing has, so the TV can read nothing of theirs until they say yes.
ALTER TABLE display_device ADD COLUMN ask_first INTEGER NOT NULL DEFAULT 0 CHECK (ask_first IN (0, 1));
ALTER TABLE display_device ADD COLUMN resting BLOB;
CREATE UNIQUE INDEX display_device_resting ON display_device(resting) WHERE resting IS NOT NULL;
