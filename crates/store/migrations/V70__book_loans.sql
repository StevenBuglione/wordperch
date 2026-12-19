-- Lending a book to another reader in the household (#100). See docs/v2.0/platform/lending.md.
-- book_id is the work ID (#90), so a loan holds whichever library's copy the lender opens. The borrower's notes,
-- position and confirmed reading are keyed by their own reader and the work or edition, never by the loan, so they
-- outlive it.
CREATE TABLE book_loan (
    id TEXT PRIMARY KEY,
    book_id TEXT NOT NULL,
    lender_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    borrower_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    lent_at INTEGER NOT NULL,
    due_at INTEGER NOT NULL,
    renewed INTEGER NOT NULL DEFAULT 0 CHECK (renewed IN (0, 1)),
    ended_at INTEGER,
    ended_reason TEXT CHECK (ended_reason IN ('returned', 'recalled', 'expired', 'lender_lost_access', 'lending_off')),
    CHECK (lender_id <> borrower_id),
    CHECK ((ended_at IS NULL) = (ended_reason IS NULL))
);
-- One open loan of a book to a reader at a time.
CREATE UNIQUE INDEX book_loan_open ON book_loan(book_id, borrower_id) WHERE ended_at IS NULL;
CREATE INDEX book_loan_lender ON book_loan(lender_id, book_id) WHERE ended_at IS NULL;
