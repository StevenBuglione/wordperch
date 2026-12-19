use super::{Connection, Result, Status};
use wordperch_store::Sqlite;

impl wordperch_study_api::jobs::Jobs<Sqlite> for crate::Study {
    #[inline]
    fn job(db: &Connection, user: &str, edition: &str, id: &str, now: i64) -> Result<Status> {
        super::job(db, user, edition, id, now)
    }

    #[inline]
    fn latest(db: &Connection, user: &str, edition: &str, href: &str, now: i64) -> Result<Option<Status>> {
        super::latest(db, user, edition, href, now)
    }

    #[inline]
    fn cancel(db: &Connection, user: &str, edition: &str, id: &str, now: i64) -> Result<Status> {
        super::cancel(db, user, edition, id, now)
    }
}
