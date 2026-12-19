use std::sync::Arc;

use wordperch_accounts::vault::{self, CODEX};
use wordperch_accounts::{Error, now};
use wordperch_crypto::tink::Aead;
use wordperch_store::Store;
use zeroize::Zeroizing;

pub type AeadFn = Arc<dyn Fn() -> Option<Arc<Aead>> + Send + Sync>;

#[derive(Clone)]
pub struct Vault {
    store: Arc<Store>,
    aead: AeadFn,
}

impl std::fmt::Debug for Vault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Vault(codex)")
    }
}

fn reason(error: &Error) -> String {
    match error {
        Error::Failure(code) => (*code).to_owned(),
        _ => "reader_unavailable".to_owned(),
    }
}

impl Vault {
    pub fn new(store: Arc<Store>, aead: AeadFn) -> Self {
        Self { store, aead }
    }

    async fn blocking<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Store, Option<Arc<Aead>>) -> Result<T, Error> + Send + 'static,
    ) -> Result<T, Error> {
        let (store, aead) = (Arc::clone(&self.store), (self.aead)());
        tokio::task::spawn_blocking(move || work(&store, aead))
            .await
            .unwrap_or(Err(Error::Internal("vault")))
    }

    pub async fn state(&self, reader: &str) -> Option<String> {
        let reader = reader.to_owned();
        self.blocking(move |store, _| {
            let all = store.read(|db| vault::statuses(db, &reader, now()))?;
            Ok(all
                .into_iter()
                .find(|s| s.kind == CODEX.kind && s.provider == CODEX.provider)
                .map(|s| s.state))
        })
        .await
        .ok()
        .flatten()
    }

    pub async fn reveal(&self, reader: &str) -> Result<Zeroizing<String>, String> {
        let reader = reader.to_owned();
        self.blocking(move |store, aead| {
            let aead = aead.ok_or(Error::Failure("reader_unavailable"))?;
            let time = now();
            let opened = store.read(|db| vault::opened(db, &aead, &reader, CODEX, time))?;
            let (secret, stale) = opened.ok_or(Error::Failure("credential_required"))?;
            if stale {
                store.write(|tx| vault::mark_used(tx, &reader, CODEX, time))?;
            }
            Ok(secret)
        })
        .await
        .map_err(|e| reason(&e))
    }

    pub async fn link(&self, reader: &str, secret: Zeroizing<String>) -> Result<(), String> {
        let reader = reader.to_owned();
        self.blocking(move |store, aead| {
            let aead = aead.ok_or(Error::Failure("reader_unavailable"))?;
            store.write(|tx| vault::link(tx, &aead, &reader, CODEX, &secret, now()))?;
            Ok(())
        })
        .await
        .map_err(|e| reason(&e))
    }

    pub async fn replace_if(
        &self,
        reader: &str,
        expected: Zeroizing<String>,
        secret: Zeroizing<String>,
    ) -> Result<bool, String> {
        let reader = reader.to_owned();
        self.blocking(move |store, aead| {
            let aead = aead.ok_or(Error::Failure("reader_unavailable"))?;
            store.write(|tx| vault::replace_if(tx, &aead, &reader, CODEX, &expected, &secret, now()))
        })
        .await
        .map_err(|e| reason(&e))
    }

    pub async fn remove(&self, reader: &str) -> bool {
        let reader = reader.to_owned();
        self.blocking(move |store, _| {
            let time = now();
            let all = store.read(|db| vault::statuses(db, &reader, time))?;
            let Some(handle) = all
                .into_iter()
                .find(|s| s.kind == CODEX.kind && s.provider == CODEX.provider)
                .map(|s| s.handle)
            else {
                return Ok(false);
            };
            store.write(|tx| vault::remove(tx, &reader, &handle, time))?;
            Ok(true)
        })
        .await
        .unwrap_or(false)
    }

    pub async fn needs_relink(&self, reader: &str) {
        let reader = reader.to_owned();
        let _ = self
            .blocking(move |store, _| store.write(|tx| vault::needs_relink(tx, &reader, CODEX, now())))
            .await;
    }
}
