use super::{Pending, Result, Started, Transaction};
use wordperch_store::Sqlite;

impl wordperch_accounts_api::oidc_sign_in::OidcSignIn<Sqlite> for crate::Accounts {
    #[inline]
    fn start(db: &Transaction<'_>, started: Started<'_>, now: i64) -> Result<()> {
        super::start(db, started, now)
    }

    #[inline]
    fn take(db: &Transaction<'_>, state: &str, binding: Option<&str>, now: i64) -> Result<Option<Pending>> {
        super::take(db, state, binding, now)
    }
}
