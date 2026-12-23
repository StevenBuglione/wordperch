use serde::Serialize;
use wordperch_core::db::Db;

pub const DAYS: i64 = 21;

pub const SECONDS: i64 = DAYS * 24 * 3600;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loan {
    pub id: String,
    pub book: String,
    pub lender: String,
    pub borrower: String,
    pub due_at: i64,
    pub renewed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    Returned,
    Recalled,
    Expired,
    LenderLostAccess,
    LendingOff,
}

impl Reason {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Returned => "returned",
            Self::Recalled => "recalled",
            Self::Expired => "expired",
            Self::LenderLostAccess => "lender_lost_access",
            Self::LendingOff => "lending_off",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Candidate {
    pub id: String,
    pub name: String,
}

pub trait Loans<D: Db> {
    fn expire(db: &D::Conn, now: i64) -> Result<(), D::Failure>;
    fn overdue(db: &D::Conn, now: i64) -> Result<bool, D::Failure>;
    fn open(db: &D::Conn, borrower: &str, book: &str, now: i64) -> Result<Option<Loan>, D::Failure>;
    fn by_id(db: &D::Conn, id: &str, now: i64) -> Result<Option<Loan>, D::Failure>;
    fn borrowed(db: &D::Conn, borrower: &str, now: i64) -> Result<Vec<Loan>, D::Failure>;
    fn lent(db: &D::Conn, lender: &str, book: &str, now: i64) -> Result<Vec<Loan>, D::Failure>;
    fn lend(db: &D::Conn, book: &str, lender: &str, borrower: &str, now: i64, offset: i32) -> Result<Loan, D::Failure>;
    fn renew(db: &D::Conn, loan: &Loan) -> Result<Loan, D::Failure>;
    fn end(db: &D::Conn, loan: &Loan, reason: Reason, now: i64) -> Result<(), D::Failure>;
    fn end_all(db: &D::Conn, now: i64) -> Result<(), D::Failure>;
    fn reader_name(db: &D::Conn, id: &str) -> Result<String, D::Error>;
    fn household(db: &D::Conn, connection: &str, except: &[&str]) -> Result<Vec<Candidate>, D::Error>;
}
