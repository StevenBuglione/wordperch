use super::{Change, Connection, Found, Progress, Result, Transaction};
use wordperch_store::Sqlite;

impl wordperch_accounts_api::household::Household<Sqlite> for crate::Accounts {
    #[inline]
    fn setting(db: &Connection, name: &str) -> Result<Option<String>> {
        super::setting(db, name)
    }

    #[inline]
    fn set_setting(db: &Connection, name: &str, value: &str) -> Result<()> {
        super::set_setting(db, name, value)
    }

    #[inline]
    fn record_found(tx: &Transaction<'_>, found: &Found) -> Result<()> {
        super::record_found(tx, found)
    }

    #[inline]
    fn progress(db: &Connection) -> Result<Progress> {
        super::progress(db)
    }

    #[inline]
    fn change(tx: &Transaction<'_>, change: &Change) -> Result<Progress> {
        super::change(tx, change)
    }
}
