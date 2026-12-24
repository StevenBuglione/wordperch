use rusqlite::{Connection, Transaction};
use wordperch_accounts_api::local::{Enrolled, Enrollment, Invitation, NewAccount, NewPassword, Renewed};
use wordperch_accounts_api::reader::Grant;
use wordperch_store::{Result, Sqlite, Store};

impl wordperch_accounts_api::local::Local<Sqlite> for crate::Accounts {
    #[inline]
    fn invite(
        tx: &Transaction<'_>,
        owner: Option<&str>,
        username: Option<&str>,
        reader: Option<&str>,
        now: i64,
    ) -> Result<Invitation> {
        super::invite(tx, owner, username, reader, now)
    }

    #[inline]
    fn enroll(store: &Store, request: Enrollment<'_>, now: i64) -> Result<Enrolled> {
        super::enroll(store, request, now)
    }

    #[inline]
    fn finish(store: &Store, request: NewAccount<'_>, now: i64) -> Result<String> {
        super::finish(store, request, now)
    }

    #[inline]
    fn keep_earlier_sessions(tx: &Transaction<'_>) -> Result<usize> {
        super::keep_earlier_sessions(tx)
    }

    #[inline]
    fn login(store: &Store, username: &str, password: &str, now: i64) -> Result<String> {
        super::login(store, username, password, now)
    }

    #[inline]
    fn recover(store: &Store, username: &str, code: &str, password: &str, now: i64) -> Result<String> {
        super::recover(store, username, code, password, now)
    }

    #[inline]
    fn choose_password(store: &Store, request: NewPassword<'_>, now: i64) -> Result<Renewed> {
        super::choose_password(store, request, now)
    }

    #[inline]
    fn revoke(tx: &Transaction<'_>, token: &str, now: i64) -> Result<String> {
        super::revoke(tx, token, now)
    }

    #[inline]
    fn unnamed(db: &Connection) -> Result<bool> {
        super::unnamed(db)
    }

    #[inline]
    fn enrolled(db: &Connection, reader: &str) -> Result<bool> {
        super::enrolled(db, reader)
    }

    #[inline]
    fn username(db: &Connection, reader: &str) -> Result<Option<String>> {
        super::username(db, reader)
    }

    #[inline]
    fn profile(db: &Connection, token: Option<&str>, now: i64) -> Result<Grant> {
        super::profile(db, token, now)
    }
}
