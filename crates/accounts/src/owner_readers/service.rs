use super::{Connection, Counts, Readers, Result, Transaction};
use wordperch_store::Sqlite;

impl wordperch_accounts_api::owner_readers::OwnerReaders<Sqlite> for crate::Accounts {
    #[inline]
    fn active_source(db: &Connection) -> Result<Option<(String, String)>> {
        super::active_source(db)
    }

    #[inline]
    fn counts(db: &Connection, now: i64) -> Result<Counts> {
        super::counts(db, now)
    }

    #[inline]
    fn list(db: &Connection, now: i64) -> Result<Readers> {
        super::list(db, now)
    }

    #[inline]
    fn name(db: &Connection, id: &str) -> Result<Option<String>> {
        super::name(db, id)
    }

    #[inline]
    fn oidc_linked(db: &Connection, id: &str) -> Result<bool> {
        super::oidc_linked(db, id)
    }

    #[inline]
    fn last_groups(db: &Connection, id: &str) -> Result<Vec<String>> {
        super::last_groups(db, id)
    }

    #[inline]
    fn sign_in_email(db: &Connection, id: &str) -> Result<Option<String>> {
        super::sign_in_email(db, id)
    }

    #[inline]
    fn set_sign_in_email(tx: &Transaction<'_>, id: &str, email: Option<&str>, now: i64) -> Result<bool> {
        super::set_sign_in_email(tx, id, email, now)
    }
}
