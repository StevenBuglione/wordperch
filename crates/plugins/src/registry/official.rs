use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use wordperch_artifacts::signing::{self, Keys};

use super::oci::{Download, Oci, Opened, PACKAGE_UNSIGNED, UNSIGNED};
use super::wire::{CatalogEntry, RegistryKeyOut, RegistryOut};
use super::{Error, Failure, Registries};
use crate::blocks::WORDPERCH;
use crate::signed::{self, Kind, Signed};

pub const WORDPERCH_LIST: &str = "ghcr.io/stevenbuglione/wordperch-plugins";
pub const WORDPERCH_LIST_HOSTS: &[&str] = &["ghcr.io", "pkg-containers.githubusercontent.com"];

const LABEL: &str = "WordPerch";
const PATIENCE: Duration = Duration::from_secs(10);
const FRESH_SECONDS: i64 = 600;
const RETRY_SECONDS: i64 = 60;

#[derive(Debug, Clone, Default)]
pub(crate) struct Pinned {
    pub keys: Keys,
    pub order: Vec<String>,
}

impl Pinned {
    pub(super) fn of(texts: &[&str]) -> Self {
        let mut pinned = Self::default();
        for raw in texts.iter().filter_map(|text| signing::decode_key(text)) {
            let id = signing::key_id(&raw);
            pinned.keys.insert(id.clone(), raw.to_vec());
            pinned.order.push(id);
        }
        pinned
    }

    pub(super) fn unordered(keys: Keys) -> Self {
        Self {
            order: keys.keys().cloned().collect(),
            keys,
        }
    }

    fn rank(&self, key: &str) -> Option<usize> {
        self.order.iter().position(|one| one == key)
    }

    pub(crate) fn has(&self, key: &str) -> bool {
        self.rank(key).is_some()
    }

    pub(crate) fn outranks(&self, key: &str, other: &str) -> bool {
        self.rank(key) > self.rank(other)
    }
}

type Read = (i64, Result<Arc<Opened>, Failure>);

#[derive(Debug, Clone)]
pub(super) struct Official {
    address: String,
    oci: Oci,
    read: Arc<Mutex<Option<Read>>>,
}

impl Official {
    pub(super) fn new(address: &str, oci: Oci) -> Self {
        Self {
            address: address.to_owned(),
            oci,
            read: Arc::default(),
        }
    }

    fn remembered(&self, now: i64) -> Option<Result<Arc<Opened>, Failure>> {
        let read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        let (at, found) = read.as_ref()?;
        let lasts = if found.is_ok() { FRESH_SECONDS } else { RETRY_SECONDS };
        (at.saturating_add(lasts) > now && *at <= now).then(|| found.clone())
    }

    fn remember(&self, read: Option<Read>) {
        *self.read.lock().unwrap_or_else(PoisonError::into_inner) = read;
    }
}

fn older(detail: &str) -> Error {
    Failure::new("registry_older", 409, detail).into()
}

impl Registries {
    pub(super) fn official(&self) -> Option<RegistryOut> {
        let official = self.official.as_ref()?;
        let key = |id: &String| RegistryKeyOut {
            id: id.clone(),
            added_at: 0,
        };
        Some(RegistryOut {
            id: WORDPERCH.to_owned(),
            label: LABEL.to_owned(),
            url: official.address.clone(),
            keys: self.wordperch.order.iter().map(key).collect(),
            added_at: 0,
        })
    }

    pub(super) fn sources(&self) -> Result<Vec<RegistryOut>, Error> {
        let mut sources: Vec<RegistryOut> = self.official().into_iter().collect();
        sources.extend(self.registries()?.registries);
        Ok(sources)
    }

    pub(super) fn oci(&self, registry: &str) -> &Oci {
        match &self.official {
            Some(official) if registry == WORDPERCH => &official.oci,
            _ => &self.oci,
        }
    }

    pub(super) async fn opened(&self, registry: &RegistryOut, keys: &Keys) -> Result<Opened, Error> {
        let good = self.unblocked(&registry.id, keys).await?;
        let opened = match self.oci(&registry.id).catalog(&registry.url, &good).await {
            Err(failure) if failure.code == UNSIGNED && good.len() < keys.len() => {
                self.oci(&registry.id).catalog(&registry.url, keys).await?
            }
            read => read?,
        };
        self.take(registry, keys, &opened).await?;
        Ok(opened)
    }

    pub(super) async fn browsed(&self, registry: &RegistryOut) -> Result<Arc<Opened>, Error> {
        let (_, keys) = self.trusted(&registry.id).await?;
        let Some(official) = self.official.as_ref().filter(|_| registry.id == WORDPERCH) else {
            return self.opened(registry, &keys).await.map(Arc::new);
        };
        let now = (self.now)();
        if let Some(remembered) = official.remembered(now) {
            return Ok(remembered?);
        }
        let read = match tokio::time::timeout(PATIENCE, self.opened(registry, &keys)).await {
            Ok(Ok(opened)) => Ok(Arc::new(opened)),
            Ok(Err(Error::Refused(failure))) => Err(failure),
            Ok(Err(error)) => return Err(error),
            Err(_) => Err(Failure::new("registry_unreachable", 502, "The registry didn't answer.")),
        };
        official.remember(Some((now, read.clone())));
        Ok(read?)
    }

    pub(super) fn look_again(&self, registry: &str) {
        if let Some(official) = self.official.as_ref().filter(|_| registry == WORDPERCH) {
            official.remember(None);
        }
    }

    pub(super) async fn package(
        &self,
        registry: &RegistryOut,
        entry: &CatalogEntry,
        keys: &Keys,
    ) -> Result<Download, Error> {
        let good = self.unblocked(&registry.id, keys).await?;
        let oci = self.oci(&registry.id);
        match oci.package(&registry.url, entry, &good).await {
            Err(failure) if failure.code == PACKAGE_UNSIGNED && good.len() < keys.len() => {
                Ok(oci.package(&registry.url, entry, keys).await?)
            }
            read => Ok(read?),
        }
    }

    async fn unblocked(&self, registry: &str, keys: &Keys) -> Result<Keys, Error> {
        let blocks = self.blocks().await?;
        let mut good = keys.clone();
        good.retain(|key, _| blocks.key(Some(registry), key).is_none());
        Ok(good)
    }

    async fn take(&self, registry: &RegistryOut, keys: &Keys, opened: &Opened) -> Result<(), Error> {
        let blocks = self.blocks().await?;
        let trusted = |key: &str| keys.contains_key(key) && blocks.key(Some(&registry.id), key).is_none();
        if !trusted(&opened.signed_by) {
            return Ok(());
        }
        let source = registry.id.clone();
        let kept = self
            .blocking(move |db| Ok(signed::newest(db, Kind::Catalog, &source)?))
            .await?
            .filter(|kept| trusted(&kept.key));
        let serial = match (opened.catalog.serial, &kept) {
            (Some(serial), _) if serial >= 0 => serial,
            (None, None) if registry.id != WORDPERCH => return Ok(()),
            _ => return Err(older("The list has no number, so its age can't be checked.")),
        };
        if let Some(kept) = kept {
            if serial < kept.serial {
                return Err(older("The list is older than the one this server already read."));
            }
            if serial == kept.serial && kept.digest != opened.digest {
                return Err(older("The list changed without a new number."));
            }
            if serial == kept.serial {
                return Ok(());
            }
        }
        let taken = Signed {
            serial,
            digest: opened.digest.clone(),
            key: opened.signed_by.clone(),
        };
        let (source, at) = (registry.id.clone(), (self.now)());
        self.blocking_write(move |db| Ok(signed::keep(db, Kind::Catalog, &source, &taken, at)?))
            .await
    }
}
