use super::{Connection, Error, Inbox, Result, Visible};
use wordperch_store::Sqlite;

impl<L: wordperch_reading_api::library::Library<Sqlite>> wordperch_reading_api::inbox::InboxCalls<Sqlite>
    for crate::Reading<L>
{
    #[inline]
    fn inbox(
        db: &Connection,
        principal: &str,
        device: Option<&str>,
        now: i64,
        visible: &mut Visible<'_, Error>,
    ) -> Result<Inbox> {
        super::inbox::<L>(db, principal, device, now, visible)
    }
}
