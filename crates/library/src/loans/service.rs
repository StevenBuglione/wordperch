use super::{Candidate, Connection, Loan, Reason, Result};
use wordperch_store::Sqlite;

impl wordperch_library_api::loans::Loans<Sqlite> for crate::Library {
    #[inline]
    fn expire(db: &Connection, now: i64) -> Result<()> {
        super::expire(db, now)
    }

    #[inline]
    fn overdue(db: &Connection, now: i64) -> Result<bool> {
        super::overdue(db, now)
    }

    #[inline]
    fn open(db: &Connection, borrower: &str, book: &str, now: i64) -> Result<Option<Loan>> {
        super::open(db, borrower, book, now)
    }

    #[inline]
    fn by_id(db: &Connection, id: &str, now: i64) -> Result<Option<Loan>> {
        super::by_id(db, id, now)
    }

    #[inline]
    fn borrowed(db: &Connection, borrower: &str, now: i64) -> Result<Vec<Loan>> {
        super::borrowed(db, borrower, now)
    }

    #[inline]
    fn lent(db: &Connection, lender: &str, book: &str, now: i64) -> Result<Vec<Loan>> {
        super::lent(db, lender, book, now)
    }

    #[inline]
    fn lend(db: &Connection, book: &str, lender: &str, borrower: &str, now: i64, offset: i32) -> Result<Loan> {
        super::lend(db, book, lender, borrower, now, offset)
    }

    #[inline]
    fn renew(db: &Connection, loan: &Loan) -> Result<Loan> {
        super::renew(db, loan)
    }

    #[inline]
    fn end(db: &Connection, loan: &Loan, reason: Reason, now: i64) -> Result<()> {
        super::end(db, loan, reason, now)
    }

    #[inline]
    fn end_all(db: &Connection, now: i64) -> Result<()> {
        super::end_all(db, now)
    }

    #[inline]
    fn reader_name(db: &Connection, id: &str) -> rusqlite::Result<String> {
        super::reader_name(db, id)
    }

    #[inline]
    fn household(db: &Connection, connection: &str, except: &[&str]) -> rusqlite::Result<Vec<Candidate>> {
        super::household(db, connection, except)
    }
}
