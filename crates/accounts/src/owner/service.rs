use super::{Claim, Connection, Result, Stay, Transaction};
use wordperch_store::Sqlite;

impl wordperch_accounts_api::owner::Owner<Sqlite> for crate::Accounts {
    #[inline]
    fn name(db: &Connection) -> Result<Option<String>> {
        super::name(db)
    }

    #[inline]
    fn for_session(db: &Connection, token: Option<&str>, now: i64) -> Result<Option<String>> {
        super::for_session(db, token, now)
    }

    #[inline]
    fn claim(db: &Transaction<'_>, token: &str, name: &str, stay: Stay, now: i64) -> Result<Claim> {
        super::claim(db, token, name, stay, now)
    }
}
