use super::{Connection, File, Options, Result};
use wordperch_store::Sqlite;

impl wordperch_reading_api::export::Export<Sqlite> for crate::Reading {
    #[inline]
    fn options_checked(this: &Options) -> Result<Options> {
        super::options_checked(this)
    }

    #[inline]
    fn export(db: &Connection, principal: &str, name: &str, now: i64, options: &Options) -> Result<File> {
        super::export(db, principal, name, now, options)
    }
}
