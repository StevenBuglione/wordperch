use wordperch_core::db::Db;

use crate::{Card, Viewer};

pub const STARTED_MS: u64 = 60_000;
pub const FINISHED_PERCENT: u64 = 95;

#[derive(Debug, Clone, Copy)]
pub struct Report<'a> {
    pub play: &'a str,
    pub started_at: i64,
    pub at_ms: u64,
    pub duration_ms: Option<u64>,
    pub device: Option<&'a str>,
    pub now: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Watched {
    pub card: Card,
    pub started_at: i64,
    pub ended_at: i64,
}

pub trait Watching<D: Db> {
    fn going(db: &D::Conn, viewer: Viewer<'_>, most: usize) -> Result<Vec<Card>, D::Failure>;
    fn last_watched(db: &D::Conn, viewer: Viewer<'_>, first: &Card) -> Result<Option<i64>, D::Failure>;
    fn after(db: &D::Conn, viewer: Viewer<'_>, episode: &str) -> Result<Option<Card>, D::Failure>;
    fn report(tx: &D::Tx<'_>, reader: &str, work: &str, report: &Report<'_>) -> Result<(), D::Failure>;
    fn mark(tx: &D::Tx<'_>, reader: &str, work: &str, watched: bool, now: i64) -> Result<(), D::Failure>;
    fn keep_off_tv(tx: &D::Tx<'_>, reader: &str, work: &str, off: bool) -> Result<(), D::Failure>;
    fn history(db: &D::Conn, viewer: Viewer<'_>, before: Option<i64>, most: usize) -> Result<Vec<Watched>, D::Failure>;
    fn forget_history(tx: &D::Tx<'_>, reader: &str) -> Result<(), D::Failure>;
}
