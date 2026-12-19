use super::{Attachment, Command, Connection, Owner, Result, Revision, Share};
use wordperch_store::Sqlite;

impl<L: wordperch_reading_api::library::Library<Sqlite>> wordperch_reading_api::display::Display<Sqlite>
    for crate::Reading<L>
{
    #[inline]
    fn share(db: &Connection, owner: Owner<'_>, place: &Share<'_>, epoch: &str, now: i64) -> Result<Revision> {
        super::share(db, owner, place, epoch, now)
    }

    #[inline]
    fn command(
        db: &Connection,
        reader: &str,
        edition: &str,
        session: &[u8],
        command: &Command<'_>,
        now: i64,
    ) -> Result<Revision> {
        super::command(db, reader, edition, session, command, now)
    }

    #[inline]
    fn display_self(db: &Connection, verifier: &[u8], now: i64) -> Result<String> {
        super::display_self(db, verifier, now)
    }

    #[inline]
    fn attachment(db: &Connection, device: &str, now: i64) -> Result<Option<Attachment>> {
        super::attachment(db, device, now)
    }

    #[inline]
    fn word(db: &Connection, edition: &str, href: &str, offset: i32) -> Result<String> {
        super::word(db, edition, href, offset)
    }
}
