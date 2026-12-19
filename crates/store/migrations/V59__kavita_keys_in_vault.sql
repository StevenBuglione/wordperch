-- Each reader's Kavita key moves into their credential vault (#91). The server moves the keys itself at start, once
-- the installation key is loaded, because SQL can't open them. Until a row is moved, key_ciphertext holds the sealed
-- key as before; afterwards it holds a random link generation that fences off responses to an older key.
ALTER TABLE library_reader ADD COLUMN key_in_vault INTEGER NOT NULL DEFAULT 0 CHECK (key_in_vault IN (0, 1));
