use super::{Connection, File, Notebook, Options, Result};
use wordperch_store::Sqlite;

impl<L: wordperch_reading_api::library::Library<Sqlite>> wordperch_reading_api::export::Export<Sqlite>
    for crate::Reading<L>
{
    #[inline]
    fn options_checked(this: &Options) -> Result<Options> {
        super::options_checked(this)
    }

    #[inline]
    fn export(
        db: &Connection,
        principal: &str,
        name: &str,
        now: i64,
        options: &Options,
        notebook: Notebook,
    ) -> Result<File> {
        super::export::<L>(db, principal, name, now, options, notebook)
    }
}
