use wordperch_core::db::Db;

pub const PAUSE: i64 = 30 * 60;
pub const KEPT: i64 = 30 * 86_400;
pub const LISTED: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Payer {
    Nobody,
    Owner,
    Reader,
}

#[derive(Debug, Clone, Copy)]
pub struct Sent<'a> {
    pub reader: &'a str,
    pub book: &'a str,
    pub speaker: &'a str,
    pub name: &'a str,
    pub destination: &'a str,
    pub payer: Payer,
    pub characters: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receipt {
    pub id: String,
    pub book: String,
    pub name: String,
    pub destination: String,
    pub payer: Payer,
    pub passages: i64,
    pub characters: i64,
    pub started_at: i64,
    pub last_at: i64,
}

pub trait Receipts<D: Db> {
    fn record(db: &D::Conn, sent: &Sent<'_>, now: i64) -> Result<(), D::Failure>;
    fn recent(db: &D::Conn, reader: &str, now: i64) -> Result<Vec<Receipt>, D::Failure>;
    fn clear(db: &D::Conn, reader: &str) -> Result<(), D::Failure>;
    fn expire(db: &D::Conn, now: i64) -> Result<(), D::Failure>;
}
