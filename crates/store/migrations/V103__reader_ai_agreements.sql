-- What a reader agreed to before connecting an AI program that must be explained first (#156, #320), such as one whose
-- maker keeps prompts. disclosure is the SHA-256 of the text they were shown: another text means they are asked again,
-- and until then nothing is sent. adult is 1 when they also confirmed being 18 or older. Disconnecting deletes the row.
CREATE TABLE reader_ai_agreement (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    provider TEXT NOT NULL CHECK (length(provider) BETWEEN 1 AND 64),
    disclosure TEXT NOT NULL CHECK (length(disclosure) = 64),
    adult INTEGER NOT NULL CHECK (adult IN (0, 1)),
    agreed_at INTEGER NOT NULL,
    PRIMARY KEY (principal_id, provider)
);
