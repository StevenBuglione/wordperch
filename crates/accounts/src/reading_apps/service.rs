use super::{Connection, Created, List, Result};
use wordperch_store::Sqlite;

impl wordperch_accounts_api::reading_apps::ReadingApps<Sqlite> for crate::Accounts {
    #[inline]
    fn create(db: &Connection, principal: &str, label: &str, now: i64) -> Result<Created> {
        super::create(db, principal, label, now)
    }

    #[inline]
    fn list(db: &Connection, principal: &str) -> Result<List> {
        super::list(db, principal)
    }

    #[inline]
    fn revoke(db: &Connection, principal: &str, id: &str, now: i64) -> Result<()> {
        super::revoke(db, principal, id, now)
    }
}
