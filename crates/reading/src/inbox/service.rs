use super::{Connection, Error, Inbox, Language, Result, Visible};
use wordperch_store::Sqlite;

impl<L: wordperch_reading_api::library::Library<Sqlite>> wordperch_reading_api::inbox::InboxCalls<Sqlite>
    for crate::Reading<L>
{
    #[inline]
    fn inbox(
        db: &Connection,
        principal: &str,
        device: Option<&str>,
        language: Language,
        now: i64,
        visible: &mut Visible<'_, Error>,
    ) -> Result<Inbox> {
        super::inbox::<L>(db, principal, device, language, now, visible)
    }
}
