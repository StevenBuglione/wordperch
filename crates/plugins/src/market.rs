mod items;
pub mod missing;
mod setups;

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use wordperch_contract::types::{
    MarketplaceGet, PluginChange, PluginChangeHow, PluginInfo, PluginStatus, PluginUpdateKind,
};
use wordperch_plugins_api::host::S3_STORAGE;
use wordperch_plugins_api::market::{Changed, Connector, Decision, ShelfSource};
use wordperch_plugins_api::registry::Failure;
use wordperch_plugins_api::registry::wire::InstallRequest;
use wordperch_store::Store;

use crate::blocks::{self, Blocks, Subject};
use crate::host::Host;
use crate::host::registry::failure;
use crate::registry::{Consent, Error, Registries, compare_versions};
use crate::shelf::{Shelf, Shelved};
use crate::state;
use crate::versions::{self, Change, Choice};

#[derive(Debug, Clone)]
pub struct Market {
    store: Arc<Store>,
    host: Host,
    registries: Registries,
    shelf: Arc<Shelf>,
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

fn refuse(code: &'static str, detail: &str) -> Error {
    Failure::new(code, 409, detail).into()
}

fn same(asked: &[String], needed: &[String]) -> bool {
    asked.iter().collect::<BTreeSet<_>>() == needed.iter().collect::<BTreeSet<_>>()
}

fn shelf_release(shelved: &Shelved) -> wordperch_contract::types::MarketplaceRelease {
    wordperch_contract::types::MarketplaceRelease {
        source: "WordPerch".to_owned(),
        signer: String::new(),
        digest: format!("sha256:{}", shelved.sha256),
        channel: "bundled".to_owned(),
        receipt: shelved.sha256.clone(),
    }
}

fn mark(shelved: &Shelved) -> String {
    format!("{}@{}", shelved.manifest.version, &shelved.sha256[..12])
}

impl Market {
    pub fn new(store: Arc<Store>, host: Host, registries: Registries, shelf: ShelfSource) -> Self {
        Self::with_shelf(store, host, registries, shelf.into())
    }

    pub fn with_shelf(store: Arc<Store>, host: Host, registries: Registries, shelf: Shelf) -> Self {
        host.call_as_on_the_shelf(shelf.called());
        Self {
            store,
            host,
            registries,
            shelf: Arc::new(shelf),
        }
    }

    async fn shelved(&self) -> Vec<Shelved> {
        let stock = Arc::clone(&self.shelf);
        match tokio::task::spawn_blocking(move || stock.packages()).await {
            Ok(Ok(packages)) => packages,
            Ok(Err(why)) => {
                tracing::warn!(why, "the plugin shelf couldn't be read");
                Vec::new()
            }
            Err(_) => Vec::new(),
        }
    }

    async fn on_shelf(&self, id: &str) -> Result<Shelved, Error> {
        let stock = Arc::clone(&self.shelf);
        let id = id.to_owned();
        let found = tokio::task::spawn_blocking(move || stock.package(&id)).await;
        Ok(found.map_err(|_| Failure::new("shelf_unavailable", 503, "The plugins couldn't be read."))??)
    }

    fn rejected(&self, id: &str, key: &str) -> Result<bool, Error> {
        let kept = versions::choice(&self.store, PluginUpdateKind::Plugin, id, key)?;
        Ok(kept == Some(Choice::Rejected))
    }

    pub async fn get(&self, id: &str, request: &MarketplaceGet, how: PluginChangeHow) -> Result<PluginInfo, Error> {
        if let Some(registry) = &request.registry {
            return self.get_listed(registry, id, request, how).await;
        }
        let shelved = self.on_shelf(id).await?;
        if request.receipt.as_ref().is_some_and(|pin| pin != &shelved.sha256) {
            return Err(crate::registry::receipt::changed().into());
        }
        let manifest = &shelved.manifest;
        if manifest.version != request.version {
            return Err(refuse(
                "item_changed",
                "A newer version is available. Look at it again.",
            ));
        }
        if !same(&request.permissions, &manifest.permissions) {
            return Err(refuse(
                "permissions_changed",
                "The plugin now asks for different permissions. Review them again.",
            ));
        }
        if let Some(why) = blocked(&Blocks::of(&self.store)?, &shelved) {
            return Err(blocks::blocked(&why).into());
        }
        let current = self.host.info(id).map_err(failure)?;
        let automatic = how == PluginChangeHow::Automatic;
        if let Some(current) = &current {
            if compare_versions(&manifest.version, &current.version).is_lt() {
                return Err(refuse(
                    "plugin_downgrade",
                    &format!("Older than the installed {}.", current.version),
                ));
            }
            if automatic && current.reviewed != Some(true) {
                return Err(refuse(
                    "update_not_automatic",
                    "Only plugins WordPerch reviewed update themselves.",
                ));
            }
        }
        if automatic && self.rejected(id, &mark(&shelved))? {
            return Err(refuse("update_rejected", "The owner went back from this version."));
        }
        let allow = request.allow && !automatic;
        if let Some(asked) = self.host.consented(manifest, allow).map_err(failure)? {
            return Err(asked.into());
        }
        let info = if current.is_some_and(|current| current.sha256.as_deref() == Some(shelved.sha256.as_str())) {
            self.host.approve(id, &manifest.permissions).await
        } else {
            let bytes = Arc::clone(&shelved.bytes);
            Box::pin(self.host.replace(bytes, &manifest.permissions, true, how)).await
        }
        .map_err(failure)?;
        self.registries.uninstalled(id, false)?;
        self.settled(id, &mark(&shelved))?;
        versions::adopted(&self.store, id)?;
        if let Some(program) = shelved.connects() {
            versions::settle_connector(&self.store, program)?;
        }
        Ok(info)
    }

    fn settled(&self, id: &str, key: &str) -> Result<(), Error> {
        Ok(versions::choose(
            &self.store,
            PluginUpdateKind::Plugin,
            id,
            key,
            None,
            now(),
        )?)
    }

    async fn get_listed(
        &self,
        registry: &str,
        id: &str,
        request: &MarketplaceGet,
        how: PluginChangeHow,
    ) -> Result<PluginInfo, Error> {
        if how == PluginChangeHow::Automatic && self.rejected(id, &request.version)? {
            return Err(refuse("update_rejected", "The owner went back from this version."));
        }
        let wanted = InstallRequest {
            plugin: id.to_owned(),
            version: request.version.clone(),
            permissions: request.permissions.clone(),
        };
        let consent = Consent {
            allow: request.allow && how != PluginChangeHow::Automatic,
            how,
        };
        let info = self
            .registries
            .install_with(
                registry,
                &wanted,
                &self.host,
                consent,
                Some(
                    request
                        .receipt
                        .as_deref()
                        .ok_or_else(crate::registry::receipt::changed)?,
                ),
            )
            .await?;
        self.settled(id, &request.version)?;
        Ok(info)
    }

    pub async fn go_back(&self, id: &str) -> Result<PluginInfo, Error> {
        let left = self.host.info(id).map_err(failure)?;
        let info = self.host.go_back(id).await.map_err(failure)?;
        if let Some((version, sha256)) = left.and_then(|left| Some((left.version, left.sha256?))) {
            let key = if self.shelf.package(id).is_ok_and(|shelved| shelved.sha256 == sha256) {
                format!("{version}@{}", &sha256[..12])
            } else {
                version
            };
            self.choose(PluginUpdateKind::Plugin, id, &key, Some(Choice::Rejected))?;
        }
        Ok(info)
    }

    fn choose(&self, kind: PluginUpdateKind, id: &str, key: &str, choice: Option<Choice>) -> Result<(), Error> {
        Ok(versions::choose(&self.store, kind, id, key, choice, now())?)
    }

    fn keys(&self, kind: PluginUpdateKind, id: &str, version: &str) -> Vec<String> {
        let shelved = (kind == PluginUpdateKind::Plugin)
            .then(|| self.shelf.package(id).ok())
            .flatten()
            .filter(|shelved| shelved.manifest.version == version)
            .map(|shelved| mark(&shelved));
        std::iter::once(version.to_owned()).chain(shelved).collect()
    }

    pub fn decide(
        &self,
        kind: PluginUpdateKind,
        id: &str,
        version: &str,
        decision: Option<Decision>,
    ) -> Result<(), Error> {
        let choice = decision.map(|decision| match decision {
            Decision::Rejected => Choice::Rejected,
            Decision::Later => Choice::Later,
        });
        for key in self.keys(kind, id, version) {
            self.choose(kind, id, &key, choice)?;
        }
        Ok(())
    }

    pub fn decision(&self, kind: PluginUpdateKind, id: &str, key: &str) -> Result<Option<Decision>, Error> {
        let kept = versions::choice(&self.store, kind, id, key)?;
        Ok(kept.map(|kept| match kept {
            Choice::Rejected => Decision::Rejected,
            Choice::Later => Decision::Later,
        }))
    }

    pub fn note(&self, change: &Changed) -> Result<(), Error> {
        let change = Change {
            kind: change.kind,
            id: change.id.clone(),
            name: change.name.clone(),
            from: change.from.clone(),
            to: change.to.clone(),
            how: change.how,
            at: now(),
        };
        Ok(versions::note(&self.store, &change)?)
    }

    pub fn recent(&self) -> Result<Vec<PluginChange>, Error> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for change in versions::recent(&self.store)? {
            let newest = change.kind == PluginUpdateKind::Plugin && seen.insert(change.id.clone());
            let can_go_back = newest
                && change.how != PluginChangeHow::WentBack
                && self.host.can_go_back(&change.id).map_err(failure)?.is_some();
            out.push(PluginChange {
                kind: change.kind,
                icon: self.icon(&change.id),
                name: self.shelf.entry(&change.id).map_or(change.name, |entry| entry.name),
                id: change.id,
                from: change.from,
                to: change.to,
                how: change.how,
                at: change.at,
                can_go_back,
            });
        }
        Ok(out)
    }

    pub fn automatic(&self) -> Result<bool, Error> {
        Ok(versions::automatic(&self.store)?)
    }

    pub fn set_automatic(&self, on: bool) -> Result<(), Error> {
        Ok(versions::set_automatic(&self.store, on)?)
    }

    pub fn connectors(&self) -> Vec<Connector> {
        self.host
            .connected()
            .into_iter()
            .map(|(plugin, name, program)| {
                let entry = self.shelf.entry(&plugin);
                Connector {
                    name: entry.as_ref().map_or(name, |entry| entry.name.clone()),
                    icon: entry.map_or_else(|| items::ICON.to_owned(), |entry| entry.icon),
                    plugin,
                    program,
                }
            })
            .collect()
    }

    pub async fn refresh_blocks(&self) -> Result<(), Error> {
        let stock = Arc::clone(&self.shelf);
        let store = Arc::clone(&self.store);
        let keys = self.registries.keys().clone();
        let seen = tokio::task::spawn_blocking(move || match stock.blocked() {
            Some(found) => blocks::from_shelf(&store, &found, &keys, now()),
            None => Ok(false),
        })
        .await;
        let mut changed = match seen {
            Ok(Ok(changed)) => changed,
            Ok(Err(Error::Refused(why))) => {
                tracing::warn!(why = why.detail, "the shelf's block list was refused");
                false
            }
            Ok(Err(error)) => return Err(error),
            Err(_) => false,
        };
        changed |= self.registries.refresh_blocks().await?;
        if changed {
            self.host.reconcile().await.map_err(failure)?;
        }
        Ok(())
    }

    async fn stock(&self) -> Result<Vec<Shelved>, Error> {
        let stock = Arc::clone(&self.shelf);
        let packages = tokio::task::spawn_blocking(move || stock.packages()).await;
        let packages = packages.map_err(|_| Failure::new("shelf_unavailable", 503, "The plugins couldn't be read."))?;
        Ok(packages.map_err(|why| Failure::new("shelf_unavailable", 503, &why))?)
    }

    pub async fn adopt_waiting(&self) -> Result<Vec<String>, Error> {
        self.put_back()?;
        let waiting = versions::waiting(&self.store)?;
        if waiting.is_empty() {
            return Ok(Vec::new());
        }
        let packages = self.stock().await?;
        let mut adopted = Vec::new();
        for id in waiting {
            let installed = self.host.info(&id).map_err(failure)?;
            let missing = installed.is_none_or(|info| info.status == PluginStatus::AwaitingApproval);
            let shelved = packages.iter().find(|shelved| shelved.manifest.id == id);
            if missing && !self.moved_in(&id, shelved).await {
                continue;
            }
            versions::adopted(&self.store, &id)?;
            if missing {
                adopted.push(id);
            }
        }
        Ok(adopted)
    }

    async fn moved_in(&self, id: &str, shelved: Option<&Shelved>) -> bool {
        let Some(shelved) = shelved else {
            tracing::warn!(
                id,
                "a plugin that was in use isn't on this server; install it under Plugins to use it again"
            );
            return false;
        };
        let moved = self.move_in(shelved).await;
        if let Err(why) = &moved {
            tracing::warn!(id, %why, "a part of the server could not become a plugin; trying again next start");
        }
        moved.is_ok()
    }

    async fn move_in(&self, shelved: &Shelved) -> Result<(), Error> {
        let how = PluginChangeHow::Automatic;
        let info = self
            .host
            .replace(Arc::clone(&shelved.bytes), &shelved.manifest.permissions, true, how)
            .await
            .map_err(failure)?;
        self.note(&Changed {
            kind: PluginUpdateKind::Plugin,
            id: info.id,
            name: info.name,
            from: None,
            to: info.version,
            how,
        })
    }

    pub fn settle(&self, parts: &[(&str, bool)]) -> Result<(), Error> {
        for (id, used) in parts {
            versions::settle(&self.store, id, *used)?;
        }
        Ok(())
    }

    fn put_back(&self) -> Result<(), Error> {
        if !versions::restored(&self.store)? {
            return Ok(());
        }
        for id in state::turned_on(&self.store)? {
            if self.host.info(&id).map_err(failure)?.is_none() {
                versions::wait(&self.store, &id)?;
            }
        }
        let fetched_with = self.host.info(S3_STORAGE).map_err(failure)?;
        if fetched_with.is_some_and(|info| info.status == PluginStatus::AwaitingApproval) {
            versions::wait(&self.store, S3_STORAGE)?;
        }
        Ok(versions::settle_restore(&self.store)?)
    }

    pub async fn adopt(&self, programs: &[String]) -> Result<Vec<String>, Error> {
        let mut wanted = Vec::new();
        for program in programs {
            if !versions::connector_settled(&self.store, program)? {
                wanted.push(program.as_str());
            }
        }
        if wanted.is_empty() {
            return Ok(Vec::new());
        }
        let packages = self.stock().await?;
        let mut adopted = Vec::new();
        for program in wanted {
            let Some(shelved) = packages.iter().find(|shelved| shelved.connects() == Some(program)) else {
                tracing::warn!(
                    program,
                    "an AI in use has no plugin on the shelf; trying again next start"
                );
                continue;
            };
            let id = &shelved.manifest.id;
            if self.host.info(id).map_err(failure)?.is_none() {
                let bytes = Arc::clone(&shelved.bytes);
                self.host
                    .replace(bytes, &shelved.manifest.permissions, true, PluginChangeHow::Owner)
                    .await
                    .map_err(failure)?;
            }
            versions::settle_connector(&self.store, program)?;
            adopted.push(program.to_owned());
        }
        Ok(adopted)
    }
}

fn blocked(blocks: &Blocks, shelved: &Shelved) -> Option<String> {
    blocks.why(&Subject {
        id: &shelved.manifest.id,
        version: &shelved.manifest.version,
        sha256: Some(&shelved.sha256),
        ..Subject::default()
    })
}
