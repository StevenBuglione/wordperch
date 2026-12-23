-- A reader's own answer to what an AI program's maker asks on its first screen (#320), such as whether it may use their
-- conversations to improve the program. question is the SHA-256 of what they were asked: another text means they are
-- asked again. state is 'given' until the program took the answer ('passed'), or became ready without asking because
-- the reader's account already holds one ('elsewhere'). Disconnecting deletes the row.
CREATE TABLE reader_ai_answer (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    provider TEXT NOT NULL CHECK (length(provider) BETWEEN 1 AND 64),
    question TEXT NOT NULL CHECK (length(question) = 64),
    choice INTEGER NOT NULL CHECK (choice IN (0, 1)),
    state TEXT NOT NULL CHECK (state IN ('given', 'passed', 'elsewhere')),
    answered_at INTEGER NOT NULL,
    PRIMARY KEY (principal_id, provider)
);
