use super::{Connection, Now, Report, Request, Result};
use wordperch_store::Sqlite;

impl<L: wordperch_reading_api::library::Library<Sqlite>> wordperch_reading_api::remote::Remote<Sqlite>
    for crate::Reading<L>
{
    #[inline]
    fn is_uuid(text: &str) -> bool {
        super::is_uuid(text)
    }

    #[inline]
    fn now(db: &Connection, principal: &str, device: &str, now: i64) -> Result<Now> {
        super::now(db, principal, device, now)
    }

    #[inline]
    fn book_of(db: &Connection, device: &str) -> Result<Option<String>> {
        super::book_of(db, device)
    }

    #[inline]
    fn report(db: &Connection, device: &str, principal: &str, report: &Report, now: i64) -> Result<Vec<Request>> {
        super::report(db, device, principal, report, now)
    }

    #[inline]
    fn opens(action: &str) -> Option<&str> {
        super::opens(action)
    }

    #[inline]
    fn command(db: &Connection, principal: &str, device: &str, action: &str, id: &str, now: i64) -> Result<()> {
        super::command(db, principal, device, action, id, now)
    }
}
