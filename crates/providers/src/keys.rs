use rusqlite::{Connection, Transaction};
use std::sync::Arc;
use wordperch_accounts_api::vault::{Noted, Slot, Status, Swap, Vault};
use wordperch_crypto::tink::Aead;

use wordperch_store::{Result as Stored, Sqlite};
use zeroize::Zeroizing;

use super::router::{AeadFn, ReaderKeys, Secret};

type Opened = Option<(Zeroizing<String>, bool)>;

#[derive(Clone, Copy)]
pub struct Keys {
    pub statuses: fn(&Connection, &str, i64) -> Stored<Vec<Status>>,
    pub opened: fn(&Connection, &Aead, &str, Slot, i64) -> Stored<Opened>,
    pub mark_used: fn(&Transaction<'_>, &str, Slot, i64) -> Stored<()>,
    pub link: fn(&Transaction<'_>, &Aead, &str, Slot, &str, i64) -> Stored<String>,
    pub replace_if: fn(&Transaction<'_>, &Aead, &str, Slot, &str, &str, i64) -> Stored<bool>,
    pub needs_relink: fn(&Transaction<'_>, &str, Slot, i64) -> Stored<()>,
    pub remove: fn(&Transaction<'_>, &str, &str, i64) -> Stored<()>,
    pub noted: fn(&Transaction<'_>, &str, &str, Noted, i64) -> Stored<()>,
}

impl std::fmt::Debug for Keys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Keys")
    }
}

impl Keys {
    #[must_use]
    pub fn of<V: Vault<Sqlite>>() -> Self {
        Self {
            statuses: |db, principal, now| V::statuses(db, principal, now),
            opened: |db, aead, principal, slot, now| V::opened(db, aead, principal, slot, now),
            mark_used: |tx, principal, slot, now| V::mark_used(tx, principal, slot, now),
            link: |tx, aead, principal, slot, secret, now| V::link(tx, aead, principal, slot, secret, now),
            replace_if: |tx, aead, principal, slot, expected, secret, now| {
                V::replace_if(tx, aead, principal, slot, Swap { expected, secret }, now)
            },
            needs_relink: |tx, principal, slot, now| V::needs_relink(tx, principal, slot, now),
            remove: |tx, principal, handle, now| V::remove(tx, principal, handle, now),
            noted: |tx, principal, provider, what, now| V::noted(tx, principal, provider, what, now),
        }
    }
}

#[derive(Clone)]
pub struct VaultKeys {
    store: Arc<wordperch_store::Store>,
    aead: AeadFn,
    slot: Slot,
    keys: Keys,
}

impl std::fmt::Debug for VaultKeys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("VaultKeys")
    }
}

impl VaultKeys {
    pub fn new(store: Arc<wordperch_store::Store>, aead: AeadFn, keys: Keys) -> Self {
        Self {
            store,
            aead,
            keys,
            slot: wordperch_accounts_api::vault::OPENROUTER,
        }
    }

    fn aead(&self) -> Result<Arc<Aead>, String> {
        (self.aead)().ok_or_else(|| "vault_unavailable".to_owned())
    }
}

fn reason(error: &wordperch_store::Error) -> String {
    match error {
        wordperch_store::Error::Failure(code) => (*code).to_owned(),
        wordperch_store::Error::Store(_)
        | wordperch_store::Error::Random(_)
        | wordperch_store::Error::Internal(_)
        | wordperch_store::Error::Unhandled(_) => "vault_unavailable".to_owned(),
    }
}

impl ReaderKeys for VaultKeys {
    fn has(&self, reader: &str) -> Result<bool, String> {
        let now = wordperch_store::now();
        let all = self
            .store
            .read(|db| (self.keys.statuses)(db, reader, now))
            .map_err(|e| reason(&e))?;
        Ok(all
            .iter()
            .any(|s| s.kind == self.slot.kind && s.provider == self.slot.provider && s.state == "linked"))
    }

    fn key(&self, reader: &str) -> Result<Option<Secret>, String> {
        let aead = self.aead()?;
        let now = wordperch_store::now();
        let slot = self.slot;
        let opened = self
            .store
            .read(|db| (self.keys.opened)(db, &aead, reader, slot, now))
            .map_err(|e| reason(&e))?;
        let Some((key, stale)) = opened else { return Ok(None) };
        if stale {
            self.store
                .write(|tx| (self.keys.mark_used)(tx, reader, slot, now))
                .map_err(|e| reason(&e))?;
        }
        Ok(Some(Secret::new(key.as_str())))
    }

    fn link(&self, reader: &str, key: &str) -> Result<(), String> {
        let aead = self.aead()?;
        let now = wordperch_store::now();
        let slot = self.slot;
        self.store
            .write(|tx| (self.keys.link)(tx, &aead, reader, slot, key, now))
            .map(|_| ())
            .map_err(|e| reason(&e))
    }

    fn refused(&self, reader: &str) -> Result<(), String> {
        let now = wordperch_store::now();
        let slot = self.slot;
        self.store
            .write(|tx| (self.keys.needs_relink)(tx, reader, slot, now))
            .map_err(|e| reason(&e))
    }

    fn remove(&self, reader: &str) -> Result<(), String> {
        let now = wordperch_store::now();
        let slot = self.slot;
        self.store
            .write(|tx| {
                let all = (self.keys.statuses)(tx, reader, now)?;
                for s in all
                    .iter()
                    .filter(|s| s.kind == slot.kind && s.provider == slot.provider)
                {
                    (self.keys.remove)(tx, reader, &s.handle, now)?;
                }
                Ok::<_, wordperch_store::Error>(())
            })
            .map_err(|e| reason(&e))
    }
}
