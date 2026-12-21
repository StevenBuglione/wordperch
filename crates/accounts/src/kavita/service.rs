use super::{Account, Admission, Aead, Result, Transaction, reader};
use wordperch_store::Sqlite;

impl wordperch_accounts_api::kavita::Kavita<Sqlite> for crate::Accounts {
    #[inline]
    fn attach(
        tx: &Transaction<'_>,
        aead: &Aead,
        grant: &reader::Grant,
        link: super::VerifiedLink<'_>,
        now: i64,
    ) -> Result<()> {
        super::attach(tx, aead, grant, link, now)
    }

    #[inline]
    fn sign_in(
        tx: &Transaction<'_>,
        aead: &Aead,
        key: &str,
        account: &Account<'_>,
        admission: Admission<'_>,
        now: i64,
    ) -> Result<String> {
        super::sign_in(tx, aead, key, account, admission, now)
    }

    #[inline]
    fn same_account(linked: &crate::upstream::Linked, account: &Account<'_>) -> bool {
        super::same_account(linked, account)
    }

    #[inline]
    fn relink(
        tx: &Transaction<'_>,
        aead: &Aead,
        grant: &reader::Grant,
        connection: &str,
        key: &str,
        now: i64,
    ) -> Result<()> {
        super::relink(tx, aead, grant, connection, key, now)
    }

    #[inline]
    fn unlink(tx: &Transaction<'_>, principal: &str, handle: &str, now: i64) -> Result<()> {
        super::unlink(tx, principal, handle, now)
    }

    #[inline]
    fn move_keys_into_vault(tx: &Transaction<'_>, aead: &Aead, now: i64) -> Result<usize> {
        super::move_keys_into_vault(tx, aead, now)
    }
}
