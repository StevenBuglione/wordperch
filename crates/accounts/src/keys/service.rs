use super::{Access, Connection, Created, Input, List, Result, Transaction};
use wordperch_store::Sqlite;

impl wordperch_accounts_api::keys::Keys<Sqlite> for crate::Accounts {
    #[inline]
    fn create(db: &Transaction<'_>, principal: Option<&str>, input: &Input, now: i64) -> Result<Created> {
        super::create(db, principal, input, now)
    }

    #[inline]
    fn list(db: &Connection, principal: Option<&str>, now: i64) -> Result<List> {
        super::list(db, principal, now)
    }

    #[inline]
    fn revoke(db: &Transaction<'_>, principal: Option<&str>, id: &str, now: i64) -> Result<()> {
        super::revoke(db, principal, id, now)
    }

    #[inline]
    fn token_shaped(token: &str) -> bool {
        super::token_shaped(token)
    }

    #[inline]
    fn bearer(header: &str) -> Option<&str> {
        super::bearer(header)
    }

    #[inline]
    fn scope_for(method: &str, path: &str) -> Option<&'static str> {
        super::scope_for(method, path)
    }

    #[inline]
    fn authenticate(
        db: &Connection,
        token: &str,
        connection: Option<&str>,
        now: i64,
        touch: bool,
    ) -> Result<Option<Access>> {
        super::authenticate(db, token, connection, now, touch)
    }

    #[inline]
    fn log_use(db: &Connection, access: &Access, method: &str, path: &str, status: u16, now: i64) -> Result<()> {
        super::log_use(db, access, method, path, status, now)
    }
}
