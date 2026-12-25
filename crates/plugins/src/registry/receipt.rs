use wordperch_artifacts::sha256;
use wordperch_contract::types::MarketplaceRelease;

use super::wire::{CatalogEntry, RegistryOut};
use super::{Error, Failure, Registries};
use wordperch_store::rusqlite::{OptionalExtension as _, params};

pub(crate) fn listing(source: &RegistryOut, entry: &CatalogEntry, key: &str, channel: &str) -> MarketplaceRelease {
    let mut permissions = entry.permissions.clone();
    permissions.sort();
    let identity = (
        &source.id,
        &source.url,
        key,
        channel,
        &entry.id,
        &entry.version,
        permissions,
    );
    let package = (&entry.package.repository, &entry.package.digest, entry.package.size);
    let listing = (
        &entry.name,
        &entry.publisher,
        &entry.description,
        &entry.plugin_api.min,
        &entry.plugin_api.max,
    );
    let input = serde_json::to_vec(&("wordperch.registry.v1", identity, package, listing)).unwrap_or_default();
    MarketplaceRelease {
        source: source.label.clone(),
        signer: key.to_owned(),
        digest: entry.package.digest.clone(),
        channel: channel.to_owned(),
        receipt: sha256(&input),
    }
}

pub(crate) fn changed() -> Failure {
    Failure::new(
        "plugin_release_changed",
        409,
        "The package or its publisher changed. Review it again.",
    )
}

impl Registries {
    pub(crate) fn recorded(&self, id: &str, hash: &str) -> Result<Option<(String, MarketplaceRelease)>, Error> {
        self.store.read(|db| {
            Ok(db
                .query_row(
                    "SELECT i.registry_id,coalesce(r.label,i.publisher),i.key_id,i.manifest_digest
                FROM plugin_registry_install i LEFT JOIN plugin_registry r ON r.id=i.registry_id
                WHERE i.plugin_id=? AND i.sha256=?",
                    params![id, hash],
                    |row| {
                        Ok((
                            row.get(0)?,
                            MarketplaceRelease {
                                source: row.get(1)?,
                                signer: row.get(2)?,
                                channel: "catalog".to_owned(),
                                digest: row
                                    .get::<_, Option<String>>(3)?
                                    .unwrap_or_else(|| format!("sha256:{hash}")),
                                receipt: String::new(),
                            },
                        ))
                    },
                )
                .optional()?)
        })
    }
}
