use super::{Aead, Connection, Entry, Result, Slot, Status, Swap, Transaction, Zeroizing};
use wordperch_accounts_api::vault::{Event, Noted};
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
    fn link_labelled(tx: &Transaction<'_>, aead: &Aead, principal: &str, entry: Entry<'_>, now: i64) -> Result<String> {
        super::link_labelled(tx, aead, principal, entry, now)
    }

    #[inline]
    fn replace_if(
        tx: &Transaction<'_>,
        aead: &Aead,
        principal: &str,
        slot: Slot,
        swap: Swap<'_>,
        now: i64,
    ) -> Result<bool> {
        super::replace_if(tx, aead, principal, slot, swap, now)
    }

    #[inline]
    fn statuses(db: &Connection, principal: &str, now: i64) -> Result<Vec<Status>> {
        super::statuses(db, principal, now)
    }

    #[inline]
    fn providers(db: &Connection, kind: &str) -> Result<Vec<String>> {
        super::providers(db, kind)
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
    fn remove_every(tx: &Transaction<'_>, kind: &str, provider: &str, now: i64) -> Result<usize> {
        super::remove_every(tx, kind, provider, now)
    }

    #[inline]
    fn needs_relink(tx: &Transaction<'_>, principal: &str, slot: Slot, now: i64) -> Result<()> {
        super::needs_relink(tx, principal, slot, now)
    }

    #[inline]
    fn noted(tx: &Transaction<'_>, principal: &str, provider: &str, what: Noted, now: i64) -> Result<()> {
        super::history::noted(tx, principal, provider, what, now)
    }

    #[inline]
    fn history(db: &Connection, principal: &str) -> Result<Vec<Event>> {
        super::history::of(db, principal)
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
