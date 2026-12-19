use super::{Aead, Connection, Result, Slot, Status, Transaction, Zeroizing};
use wordperch_store::Sqlite;

impl wordperch_accounts_api::vault::Vault<Sqlite> for crate::Accounts {
    #[inline]
    fn fixed(kind: &str, provider: &str) -> Option<Slot> {
        super::fixed(kind, provider)
    }

    #[inline]
    fn checked<'a>(slot: Slot, secret: &'a str, label: Option<&'a str>) -> Result<(&'a str, Option<&'a str>)> {
        super::checked(slot, secret, label)
    }

    #[inline]
    fn link(tx: &Transaction<'_>, aead: &Aead, principal: &str, slot: Slot, secret: &str, now: i64) -> Result<String> {
        super::link(tx, aead, principal, slot, secret, now)
    }

    #[inline]
    fn link_labelled(
        tx: &Transaction<'_>,
        aead: &Aead,
        principal: &str,
        slot: Slot,
        secret: &str,
        label: Option<&str>,
        now: i64,
    ) -> Result<String> {
        super::link_labelled(tx, aead, principal, slot, secret, label, now)
    }

    #[inline]
    fn replace_if(
        tx: &Transaction<'_>,
        aead: &Aead,
        principal: &str,
        slot: Slot,
        expected: &str,
        secret: &str,
        now: i64,
    ) -> Result<bool> {
        super::replace_if(tx, aead, principal, slot, expected, secret, now)
    }

    #[inline]
    fn statuses(db: &Connection, principal: &str, now: i64) -> Result<Vec<Status>> {
        super::statuses(db, principal, now)
    }

    #[inline]
    fn slot_of(db: &Connection, principal: &str, handle: &str) -> Result<Option<(String, String)>> {
        super::slot_of(db, principal, handle)
    }

    #[inline]
    fn remove(tx: &Transaction<'_>, principal: &str, handle: &str, now: i64) -> Result<()> {
        super::remove(tx, principal, handle, now)
    }

    #[inline]
    fn needs_relink(tx: &Transaction<'_>, principal: &str, slot: Slot, now: i64) -> Result<()> {
        super::needs_relink(tx, principal, slot, now)
    }

    #[inline]
    fn opened(
        db: &Connection,
        aead: &Aead,
        principal: &str,
        slot: Slot,
        now: i64,
    ) -> Result<Option<(Zeroizing<String>, bool)>> {
        super::opened(db, aead, principal, slot, now)
    }

    #[inline]
    fn mark_used(tx: &Transaction<'_>, principal: &str, slot: Slot, now: i64) -> Result<()> {
        super::mark_used(tx, principal, slot, now)
    }
}
