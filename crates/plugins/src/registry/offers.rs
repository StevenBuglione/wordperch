use std::collections::HashMap;
use std::sync::Arc;

use wordperch_contract::types::MarketplaceUnread;
use wordperch_core::language::Language;

use super::assess::{Check, Context, assess};
use super::wire::{CatalogEntry, RegistryOut};
use super::{Error, Failure, Host, Installed, Registries, registry_and_keys, rows};
use crate::blocks::{self, Blocks, Subject, WORDPERCH};
use wordperch_artifacts::signing::Keys;

pub(crate) struct Offered {
    pub release: wordperch_contract::types::MarketplaceRelease,
    pub registry: RegistryOut,
    pub entry: CatalogEntry,
    pub action: &'static str,
    pub problem: Option<String>,
    pub blocked: Option<String>,
    pub reviewed: bool,
}

#[derive(Default)]
pub(crate) struct AllOffered {
    pub offered: Vec<Offered>,
    pub unread: Vec<MarketplaceUnread>,
}

fn plain(error: Error) -> Result<Failure, Error> {
    match error {
        Error::Refused(failure) => Ok(failure),
        Error::Store(store) => Err(Error::Store(store)),
    }
}

impl Registries {
    pub(super) async fn trusted(&self, id: &str) -> Result<(RegistryOut, Keys, super::Oci), Error> {
        let id = id.to_owned();
        let wordperch = self.wordperch.clone();
        let this = self.clone();
        self.blocking(move |db| {
            let (source, keys) = registry_and_keys(db, &id, wordperch)?;
            let client = this.source(db, &source)?;
            Ok((source, keys, client))
        })
        .await
    }

    pub(super) async fn blocks(&self) -> Result<Blocks, Error> {
        let store = Arc::clone(&self.store);
        let read = tokio::task::spawn_blocking(move || Blocks::of(&store)).await;
        Ok(read.map_err(|_| Failure::new("storage_unavailable", 503, "The database didn't answer."))??)
    }

    pub(crate) fn keys(&self) -> &Keys {
        &self.wordperch
    }

    pub(crate) async fn offered(&self, host: &impl Host) -> Result<AllOffered, Error> {
        self.reconcile(host).await?;
        let mut all = AllOffered::default();
        let registries = self.registries()?.registries;
        if registries.is_empty() {
            return Ok(all);
        }
        let blocks = self.blocks().await?;
        let installed: HashMap<String, Installed> = host.plugins().into_iter().map(|p| (p.id.clone(), p)).collect();
        let origins = self.blocking(|db| Ok(rows::installs(db)?)).await?;
        for registry in registries {
            let read = async {
                let (_, keys, client) = self.trusted(&registry.id).await?;
                Box::pin(self.resolve(&registry, &client, &keys)).await
            };
            let opened = match read.await {
                Ok(opened) => opened,
                Err(error) => {
                    all.unread.push(MarketplaceUnread {
                        registry: registry.id,
                        label: registry.label,
                        problem: plain(error)?.detail,
                    });
                    continue;
                }
            };
            let reviewed = self.wordperch.contains_key(&opened.signed_by);
            for entry in opened.catalog.plugins {
                let context = Context {
                    official: reviewed,
                    shipped: installed.contains_key(&entry.id) && host.shipped(&entry.id),
                    installed: installed.get(&entry.id),
                    origin: origins.get(&entry.id),
                    registry: &registry.id,
                    language: Language::English,
                };
                let Check { action, problem, .. } = assess(&entry, &context, |fields| host.listing_problems(fields));
                let blocked = blocks.why(&Subject {
                    id: &entry.id,
                    version: &entry.version,
                    sha256: None,
                    registry: Some(&registry.id),
                    key: Some(&opened.signed_by),
                });
                all.offered.push(Offered {
                    release: super::receipt::listing(
                        &registry,
                        &entry,
                        &opened.signed_by,
                        &opened.channel,
                        &opened.stamp,
                    ),
                    registry: registry.clone(),
                    entry,
                    action,
                    problem,
                    blocked,
                    reviewed,
                });
            }
        }
        Ok(all)
    }

    pub(crate) async fn refresh_blocks(&self) -> Result<bool, Error> {
        let mut changed = false;
        for registry in self.registries()?.registries {
            let (_, keys, client) = match self.trusted(&registry.id).await {
                Ok(source) => source,
                Err(Error::Refused(_)) => continue,
                Err(error) => return Err(error),
            };
            let found = match client.blocked(&registry.url, &keys).await {
                Ok(Some(found)) => found,
                Ok(None) => continue,
                Err(failure) => {
                    tracing::warn!(
                        registry = registry.id,
                        code = failure.code,
                        "a block list couldn't be read"
                    );
                    continue;
                }
            };
            let source = if self.wordperch.contains_key(&found.signed_by) {
                WORDPERCH.to_owned()
            } else {
                registry.id.clone()
            };
            let store = Arc::clone(&self.store);
            let now = (self.now)();
            let kept = tokio::task::spawn_blocking(move || blocks::accept(&store, &source, &found.body, now)).await;
            match kept.map_err(|_| Failure::new("storage_unavailable", 503, "The database didn't answer."))? {
                Ok(new) => changed |= new,
                Err(error) => {
                    let failure = plain(error)?;
                    tracing::warn!(registry = registry.id, why = failure.detail, "a block list was refused");
                }
            }
        }
        Ok(changed)
    }
}
