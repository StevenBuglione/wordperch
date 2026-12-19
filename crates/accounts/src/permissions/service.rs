use super::{Connection, ReaderPermissions, Result, Stored};
use wordperch_store::Sqlite;

impl wordperch_accounts_api::permissions::Permissions<Sqlite> for crate::Accounts {
    #[inline]
    fn read(db: &Connection, principal: &str) -> Result<ReaderPermissions> {
        super::read(db, principal)
    }

    #[inline]
    fn read_stored(db: &Connection, principal: &str) -> Result<Stored> {
        super::read_stored(db, principal)
    }

    #[inline]
    fn set_by(db: &Connection, principal: &str) -> Result<Option<String>> {
        super::set_by(db, principal)
    }

    #[inline]
    fn write(db: &Connection, principal: &str, permissions: &Stored, now: i64, set_by: &str) -> Result<()> {
        super::write(db, principal, permissions, now, set_by)
    }
}
