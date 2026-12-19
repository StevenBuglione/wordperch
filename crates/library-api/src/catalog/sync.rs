use wordperch_core::db::Db;
use wordperch_library_provider_api::BookListing;
use wordperch_library_provider_api::SeriesListing;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncState {
    pub started_at: i64,
    pub finished_at: Option<i64>,
    pub series_total: i64,
    pub series_done: i64,
    pub failure: Option<String>,
}

impl SyncState {
    pub fn running(&self) -> bool {
        self.failure.is_none() && self.finished_at.is_none_or(|f| self.started_at > f)
    }
}

pub trait Sync<D: Db> {
    fn state(db: &D::Conn, principal: &str, connection: &str) -> Result<Option<SyncState>, D::Error>;
    fn ready(db: &D::Conn, principal: &str, connection: &str) -> Result<bool, D::Error>;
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
    #[expect(clippy::too_many_arguments, reason = "every value the operation stores")]
    fn finish(
        db: &D::Conn,
        principal: &str,
        connection: &str,
        generation: i64,
        restricted: bool,
        libraries: &[String],
        now: i64,
    ) -> Result<(), D::Error>;
    fn store_books(
        db: &D::Conn,
        principal: &str,
        connection: &str,
        listing: &SeriesListing,
        books: &[BookListing],
        now: i64,
    ) -> Result<(), D::Failure>;
}
