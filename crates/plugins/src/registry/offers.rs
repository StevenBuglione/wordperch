use std::collections::HashMap;
use std::sync::Arc;

use wordperch_contract::types::MarketplaceUnread;

use super::assess::{Check, Context, assess};
use super::wire::{CatalogEntry, RegistryOut};
use super::{Error, Failure, Host, Installed, Pinned, Registries, added, rows};
use crate::blocks::{self, Blocks, Subject, WORDPERCH};
use wordperch_artifacts::signing::Keys;

pub(crate) struct Offered {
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
    pub(super) async fn trusted(&self, id: &str) -> Result<(RegistryOut, Keys), Error> {
        let wordperch = self.wordperch.keys.clone();
        if let Some(official) = self.official().filter(|_| id == WORDPERCH) {
            return Ok((official, wordperch));
        }
        let id = id.to_owned();
        self.blocking(move |db| added(db, &id, wordperch)).await
    }

    pub(super) async fn blocks(&self) -> Result<Blocks, Error> {
        let store = Arc::clone(&self.store);
        let read = tokio::task::spawn_blocking(move || Blocks::of(&store)).await;
        Ok(read.map_err(|_| Failure::new("storage_unavailable", 503, "The database didn't answer."))??)
    }

    pub(crate) fn wordperch(&self) -> &Pinned {
        &self.wordperch
    }

    pub(crate) async fn offered(&self, host: &impl Host) -> Result<AllOffered, Error> {
        let mut all = AllOffered::default();
        let registries = self.sources()?;
        if registries.is_empty() {
            return Ok(all);
        }
        let blocks = self.blocks().await?;
        let installed: HashMap<String, Installed> = host.plugins().into_iter().map(|p| (p.id.clone(), p)).collect();
        let origins = self.blocking(|db| Ok(rows::installs(db)?)).await?;
        for registry in registries {
            let opened = match self.browsed(&registry).await {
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
            let reviewed = self.wordperch.has(&opened.signed_by);
            for entry in &opened.catalog.plugins {
                let context = Context {
                    installed: installed.get(&entry.id),
                    origin: origins.get(&entry.id),
                    registry: &registry.id,
                };
                let Check { action, problem, .. } = assess(entry, &context, |fields| host.listing_problems(fields));
                let blocked = blocks.why(&Subject {
                    id: &entry.id,
                    version: &entry.version,
                    sha256: None,
                    registry: Some(&registry.id),
                    key: Some(&opened.signed_by),
                });
                all.offered.push(Offered {
                    registry: registry.clone(),
                    entry: entry.clone(),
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
        for registry in self.sources()? {
            let (_, keys) = self.trusted(&registry.id).await?;
            let found = match self.oci(&registry.id).blocked(&registry.url, &keys).await {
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
            let pinned = self.wordperch.clone();
            let (store, source, now) = (Arc::clone(&self.store), registry.id.clone(), (self.now)());
            let kept = tokio::task::spawn_blocking(move || {
                blocks::accept_signed(&store, &source, &found.body, now, &found.signed_by, &pinned)
            })
            .await;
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
