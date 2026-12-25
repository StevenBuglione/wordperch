use std::sync::Arc;

use wordperch_artifacts::registry::{PullAccess, Registry};
use wordperch_contract::types::PluginPullAccess;
use wordperch_crypto::tink::Aead;
use wordperch_plugins_api::registry::OwnerKey;
use wordperch_store::rusqlite::{Connection, OptionalExtension as _, params};
use zeroize::Zeroizing;

use super::wire::RegistryOut;
use super::{Error, Failure, Oci, Registries, registry_and_keys, rows};

fn name(id: &str) -> String {
    format!("plugin.registry.{id}.pull")
}

fn context(source: &RegistryOut) -> Vec<u8> {
    format!("wordperch.plugin.pull.v1\0{}\0{}", source.id, source.url).into_bytes()
}

fn locked() -> Failure {
    Failure::new("registry_locked", 503, "The server cannot unlock this source.")
}

fn denied() -> Failure {
    Failure::new(
        "registry_access_required",
        422,
        "Check the source path, expiry, credential and CA certificate.",
    )
}

fn transport(url: &str, input: &PluginPullAccess, now: i64) -> Result<Oci, Failure> {
    if input.expires_at.is_some_and(|at| at <= now) || input.ca.as_ref().is_some_and(|ca| ca.len() > 32768) {
        return Err(denied());
    }
    let at = Registry::address(url).ok_or_else(denied)?;
    let pull = PullAccess::new(&at, &input.path, input.username.as_deref(), &input.secret).map_err(|_| denied())?;
    Oci::private(pull, input.ca.as_deref()).map_err(|_| denied())
}

impl Registries {
    #[must_use]
    pub fn with_owner_key(mut self, key: OwnerKey) -> Self {
        self.owner_key = Some(key);
        self
    }

    fn unlock(&self) -> Result<Arc<Aead>, Failure> {
        self.owner_key.as_ref().and_then(|get| get()).ok_or_else(locked)
    }

    pub fn change_access(&self, id: &str, input: Option<&PluginPullAccess>) -> Result<(), Error> {
        self.store.write(|db| {
            let (source, _) = registry_and_keys(db, id, self.wordperch.clone())?;
            self.save_access(db, &source, input)
        })
    }

    pub(super) fn save_access(
        &self,
        db: &Connection,
        source: &RegistryOut,
        input: Option<&PluginPullAccess>,
    ) -> Result<(), Error> {
        let now = (self.now)();
        if let Some(input) = input {
            transport(&source.url, input, now)?;
        }
        let plain = Zeroizing::new(serde_json::to_vec(&input).map_err(|_| denied())?);
        let sealed = self.unlock()?.encrypt(&plain, &context(source)).map_err(|_| locked())?;
        db.execute(
            "INSERT INTO server_secret(name,ciphertext,updated_at) VALUES(?,?,?)
            ON CONFLICT(name) DO UPDATE SET ciphertext=excluded.ciphertext,updated_at=excluded.updated_at",
            params![name(&source.id), sealed, now],
        )?;
        Ok(())
    }

    pub(super) fn source(&self, db: &Connection, source: &RegistryOut) -> Result<Oci, Error> {
        let ciphertext: Option<Vec<u8>> = db
            .query_row(
                "SELECT ciphertext FROM server_secret WHERE name=?",
                [name(&source.id)],
                |row| row.get(0),
            )
            .optional()?;
        let Some(bytes) = ciphertext else {
            return Ok(self.oci.clone());
        };
        let plain = Zeroizing::new(self.unlock()?.decrypt(&bytes, &context(source)).map_err(|_| locked())?);
        let input: Option<PluginPullAccess> = serde_json::from_slice(&plain).map_err(|_| denied())?;
        Ok(transport(&source.url, &input.ok_or_else(denied)?, (self.now)())?)
    }

    pub(super) async fn channel_source(&self, address: &str) -> Result<Oci, Failure> {
        let address = address.to_owned();
        let this = self.clone();
        self.blocking(move |db| {
            let source = rows::registries(db)?.into_iter().find(|source| source.url == address);
            source.map_or_else(|| Ok(this.oci.clone()), |source| this.source(db, &source))
        })
        .await
        .map_err(|error| match error {
            Error::Refused(failure) => failure,
            Error::Store(_) => locked(),
        })
    }
}

pub(super) fn forget(db: &Connection, id: &str) -> Result<bool, Error> {
    let removed = rows::remove_registry(db, id)?;
    if removed {
        db.execute("DELETE FROM server_secret WHERE name=?", [name(id)])?;
        db.execute(
            "DELETE FROM server_setting WHERE name=?",
            [super::channel::policy::name(id)],
        )?;
    }
    Ok(removed)
}
