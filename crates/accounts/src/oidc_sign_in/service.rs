use super::{Connection, Identity, Pending, Result, Transaction};
use wordperch_store::Sqlite;

impl wordperch_accounts_api::oidc_sign_in::OidcSignIn<Sqlite> for crate::Accounts {
    #[inline]
    fn start(
        db: &Transaction<'_>,
        state: &str,
        binding: &str,
        code_verifier: &str,
        nonce: &str,
        principal: Option<&str>,
        now: i64,
    ) -> Result<()> {
        super::start(db, state, binding, code_verifier, nonce, principal, now)
    }

    #[inline]
    fn take(db: &Transaction<'_>, state: &str, binding: Option<&str>, now: i64) -> Result<Option<Pending>> {
        super::take(db, state, binding, now)
    }

    #[inline]
    fn link(db: &Transaction<'_>, principal: &str, identity: &Identity, role: &str, now: i64) -> Result<bool> {
        super::link(db, principal, identity, role, now)
    }

    #[inline]
    fn reader_for(db: &Transaction<'_>, identity: &Identity, role: &str, now: i64) -> Result<Option<String>> {
        super::reader_for(db, identity, role, now)
    }

    #[inline]
    fn reader_session(db: &Transaction<'_>, principal: &str, now: i64) -> Result<String> {
        super::reader_session(db, principal, now)
    }

    #[inline]
    fn owner_session(db: &Transaction<'_>, now: i64) -> Result<Option<String>> {
        super::owner_session(db, now)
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
