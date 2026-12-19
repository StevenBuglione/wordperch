use super::{Connection, Here, Incoming, Report, Result, Unpacked};
use wordperch_store::Sqlite;

impl<L: wordperch_reading_api::library::Library<Sqlite>> wordperch_reading_api::restore::Restore<Sqlite>
    for crate::Reading<L>
{
    #[inline]
    fn unpack(upload: &[u8]) -> Unpacked {
        super::unpack(upload)
    }

    #[inline]
    fn parse(text: &str) -> Result<Incoming> {
        super::parse(text)
    }

    #[inline]
    fn restore(db: &Connection, principal: &str, archive: &Incoming, here: &Here<'_>, now: i64) -> Result<Report> {
        super::restore::<L>(db, principal, archive, here, now)
    }
}
