use super::{Connection, Here, Incoming, Report, Result, Unpacked};
use wordperch_store::Sqlite;

impl wordperch_reading_api::restore::Restore<Sqlite> for crate::Reading {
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
        super::restore(db, principal, archive, here, now)
    }
}
