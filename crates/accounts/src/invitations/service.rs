use super::{Invitation, Result, Transaction};
use wordperch_store::Sqlite;

impl wordperch_accounts_api::invitations::Invitations<Sqlite> for crate::Accounts {
    #[inline]
    fn invite(
        tx: &Transaction<'_>,
        owner_session: Option<&str>,
        connection: &str,
        name: &str,
        now: i64,
    ) -> Result<Invitation> {
        super::invite(tx, owner_session, connection, name, now)
    }
}
