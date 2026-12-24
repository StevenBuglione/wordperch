use super::{Connection, Identity, Linking, Opening, Result, Transaction};
use wordperch_store::Sqlite;

impl wordperch_accounts_api::outside::OutsideIdentity<Sqlite> for crate::Accounts {
    #[inline]
    fn link(db: &Transaction<'_>, principal: &str, identity: &Identity, role: &str, now: i64) -> Result<Linking> {
        super::link(db, principal, identity, role, now)
    }

    #[inline]
    fn open(db: &Transaction<'_>, identity: &Identity, role: &str, now: i64) -> Result<Opening> {
        super::open(db, identity, role, now)
    }

    #[inline]
    fn link_of(db: &Connection, principal: &str, issuer: &str) -> Result<Option<(i64, Option<i64>)>> {
        super::link_of(db, principal, issuer)
    }

    #[inline]
    fn unlink(db: &Transaction<'_>, principal: &str) -> Result<()> {
        super::unlink(db, principal)
    }
}
