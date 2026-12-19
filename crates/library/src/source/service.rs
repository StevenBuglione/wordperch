use super::{Connection, Preview, Result, Review, Reviewed, Source, Transaction};
use wordperch_store::Sqlite;

impl wordperch_library_api::source::SourceCalls<Sqlite> for crate::Library {
    #[inline]
    fn base_url(db: &Connection, connection: &str) -> rusqlite::Result<Option<String>> {
        super::base_url(db, connection)
    }

    #[inline]
    fn origin(value: &str, allow_http: bool) -> Option<String> {
        super::origin(value, allow_http)
    }

    #[inline]
    fn active(db: &Connection) -> rusqlite::Result<Option<Source>> {
        super::active(db)
    }

    #[inline]
    fn active_or_install(tx: &Transaction<'_>, origin: &str) -> Result<Source> {
        super::active_or_install(tx, origin)
    }

    #[inline]
    fn connect(tx: &Transaction<'_>, existing: Option<&str>, origin: &str, install_id: Option<&str>) -> Result<()> {
        super::connect(tx, existing, origin, install_id)
    }

    #[inline]
    fn review(tx: &Transaction<'_>, token: &str, next: &Reviewed<'_>, now: i64) -> Result<Preview> {
        super::review(tx, token, next, now)
    }

    #[inline]
    fn reviewed(db: &Connection, token: &str, id: &str, now: i64) -> Result<Review> {
        super::reviewed(db, token, id, now)
    }

    #[inline]
    fn activate(tx: &Transaction<'_>, token: &str, id: &str, now: i64) -> Result<i64> {
        super::activate(tx, token, id, now)
    }
}
