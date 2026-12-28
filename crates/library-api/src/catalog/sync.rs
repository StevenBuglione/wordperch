use serde::Serialize;
use wordperch_core::db::Db;
use wordperch_library_provider_api::SeriesListing;
use wordperch_library_provider_api::{AgeLimit, BookListing};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Arriving {
    Loading,
    Slow,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncState {
    pub started_at: i64,
    pub finished_at: Option<i64>,
    pub series_total: i64,
    pub series_done: i64,
    pub failure: Option<String>,
    pub limit: Option<AgeLimit>,
}

impl SyncState {
    pub fn running(&self) -> bool {
        self.failure.is_none() && self.finished_at.is_none_or(|f| self.started_at > f)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Finish<'a> {
    pub principal: &'a str,
    pub connection: &'a str,
    pub generation: i64,
    pub restricted: bool,
    pub libraries: &'a [String],
}

pub trait Sync<D: Db> {
    fn state(db: &D::Conn, principal: &str, connection: &str) -> Result<Option<SyncState>, D::Error>;
    fn libraries(db: &D::Conn, principal: &str, connection: &str) -> Result<Option<Vec<String>>, D::Error>;
    fn last_libraries(db: &D::Conn, principal: &str, connection: &str) -> Result<Option<Vec<String>>, D::Error>;
    fn ready(db: &D::Conn, principal: &str, connection: &str) -> Result<bool, D::Error>;
    fn browsable(db: &D::Conn, principal: &str, connection: &str, limit: Option<AgeLimit>) -> Result<bool, D::Error>;
    fn listed(
        db: &D::Conn,
        principal: &str,
        connection: &str,
        series: &[SeriesListing],
        limit: Option<AgeLimit>,
    ) -> Result<(), D::Error>;
    fn outdated(db: &D::Conn, connection: &str) -> Result<bool, D::Error>;
    fn fill_isbn13(db: &D::Conn, connection: &str) -> Result<usize, D::Error>;
    fn begin(db: &D::Conn, principal: &str, connection: &str, now: i64) -> Result<(), D::Error>;
    fn stopped(db: &D::Conn, principal: &str, connection: &str, reason: &str) -> Result<(), D::Error>;
    fn store_listed(
        db: &D::Conn,
        principal: &str,
        connection: &str,
        listed: &[SeriesListing],
        generation: i64,
    ) -> Result<Vec<String>, D::Failure>;
    fn totals(db: &D::Conn, principal: &str, connection: &str, total: usize, done: usize) -> Result<(), D::Error>;
    fn done(db: &D::Conn, principal: &str, connection: &str, done: usize) -> Result<(), D::Error>;
    fn finish(db: &D::Conn, sync: Finish<'_>, now: i64) -> Result<(), D::Error>;
    fn store_books(
        db: &D::Conn,
        principal: &str,
        connection: &str,
        listing: &SeriesListing,
        books: &[BookListing],
        now: i64,
    ) -> Result<(), D::Failure>;
}
