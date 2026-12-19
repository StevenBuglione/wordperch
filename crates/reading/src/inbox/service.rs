use super::{Connection, Error, Inbox, Result, Visible};
use wordperch_store::Sqlite;

impl wordperch_reading_api::inbox::InboxCalls<Sqlite> for crate::Reading {
    #[inline]
    fn inbox(db: &Connection, principal: &str, now: i64, visible: &mut Visible<'_, Error>) -> Result<Inbox> {
        super::inbox(db, principal, now, visible)
    }
}
