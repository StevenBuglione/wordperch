use super::{Change, Connection, Found, Progress, Result, Transaction};
use wordperch_store::Sqlite;

impl wordperch_accounts_api::household::Household<Sqlite> for crate::Accounts {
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
