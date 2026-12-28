use super::{Connection, Grant, Result, Store, Transaction};
use wordperch_store::Sqlite;

impl wordperch_accounts_api::reader::Reader<Sqlite> for crate::Accounts {
    #[inline]
    fn session_principal(db: &Connection, verifier: &[u8], now: i64) -> Result<Option<String>> {
        super::session_principal(db, verifier, now)
    }

    #[inline]
    fn active_name(db: &Connection, reader: &str) -> Result<Option<String>> {
        super::active_name(db, reader)
    }

    #[inline]
    fn current_readers(db: &Connection) -> Result<Vec<String>> {
        super::current_readers(db)
    }

    #[inline]
    fn installed(db: &Connection) -> Result<bool> {
        super::installed(db)
    }

    #[inline]
    fn sources(db: &Connection, grant: &Grant, now: i64) -> Result<Vec<String>> {
        super::sources(db, grant, now)
    }
    #[inline]
    fn source_for(db: &Connection, grant: &Grant, now: i64) -> Result<Option<String>> {
        super::source_for(db, grant, now)
    }
    #[inline]
    fn first_source(db: &Connection, grant: &Grant, now: i64) -> Result<String> {
        super::first_source(db, grant, now)
    }
    #[inline]
    fn still_a_reader(db: &Connection, reader: &str) -> Result<bool> {
        super::still_a_reader(db, reader)
    }
    #[inline]
    fn active_connection(db: &Connection) -> Result<Option<String>> {
        super::active_connection(db)
    }

    #[inline]
    fn grant(db: &Connection, token: Option<&str>, connection: &str, now: i64) -> Result<Grant> {
        super::grant(db, token, connection, now)
    }

    #[inline]
    fn for_digest(db: &Connection, digest: &[u8], connection: &str, now: i64) -> Result<Grant> {
        super::for_digest(db, digest, connection, now)
    }

    #[inline]
    fn still_current(db: &Connection, grant: &Grant, connection: &str, now: i64) -> Result<bool> {
        super::still_current(db, grant, connection, now)
    }

    #[inline]
    fn require_current(db: &Connection, grant: &Grant, connection: &str, now: i64) -> Result<()> {
        super::require_current(db, grant, connection, now)
    }

    #[inline]
    fn signed_in(store: &Store, token: Option<&str>, display: bool, now: i64) -> Result<Grant> {
        super::signed_in(store, token, display, now)
    }

    #[inline]
    fn reading<T>(
        store: &Store,
        token: Option<&str>,
        display: bool,
        now: i64,
        block: impl FnOnce(&Connection, &Grant, String) -> Result<T>,
    ) -> Result<(Grant, T)> {
        super::reading(store, token, display, now, block)
    }

    #[inline]
    fn account<T>(
        store: &Store,
        grant: &Grant,
        write: bool,
        now: i64,
        block: impl FnOnce(&Connection) -> Result<T>,
    ) -> Result<T> {
        super::account(store, grant, write, now, block)
    }

    #[inline]
    fn renew(db: &Transaction<'_>, digest: &[u8; 32], now: i64) -> Result<bool> {
        super::renew(db, digest, now)
    }

    #[inline]
    fn sign_out(db: &Transaction<'_>, token: &str) -> Result<Option<String>> {
        super::sign_out(db, token)
    }
}
