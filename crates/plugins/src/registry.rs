mod activation;
mod assess;
pub mod channel;
mod oci;
mod offers;
pub(crate) mod receipt;
mod refused;
mod rows;
mod vault;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::rand::{SecureRandom as _, SystemRandom};
use wordperch_artifacts::signing::{self, Keys};
use wordperch_contract::types::PluginChangeHow;
use wordperch_core::language::Language;
use wordperch_core::utf16;
use wordperch_store::{Connection, Store, StoreError};

pub use assess::compare_versions;
use assess::{Check, Context, assess};
use oci::Oci;
pub use oci::{BLOCKED, CATALOG};
pub(crate) use offers::Offered;
use wire::{
    CatalogEntry, InstallRequest, Listing, ListingEntry, ReaderPluginOut, ReaderPlugins, RegistryInput, RegistryList,
    RegistryOut,
};
pub use wordperch_plugins_api::registry::{Failure, Gate, wire};

use crate::blocks::{Blocks, Subject, blocked};

pub const API: (i32, i32) = (crate::manifest::API_MAJOR, crate::manifest::API_MINOR);
pub const MAX_PACKAGE: u64 = 64 * 1024 * 1024;
pub const DEFAULT_REGISTRY_KEYS: &[&str] = signing::WORDPERCH_KEYS;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{} ({}): {}", .0.code, .0.status, .0.detail)]
    Refused(Failure),
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl From<Failure> for Error {
    fn from(failure: Failure) -> Self {
        Self::Refused(failure)
    }
}

impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        Self::Store(error.into())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub granted: Vec<String>,
    pub active: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct ListingFields<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub version: &'a str,
    pub description: &'a str,
    pub publisher: &'a str,
    pub permissions: &'a [String],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageManifest {
    pub id: String,
    pub version: String,
    pub permissions: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Consent {
    pub allow: bool,
    pub how: PluginChangeHow,
}

pub trait Host: Sync {
    type Info: Send;

    fn plugins(&self) -> Vec<Installed>;

    fn installed_hash(&self, _id: &str) -> Option<String> {
        None
    }

    fn shipped(&self, _id: &str) -> bool {
        false
    }

    fn listing_problems(&self, listing: &ListingFields<'_>) -> Vec<String>;

    fn manifest(&self, package: &[u8]) -> Result<PackageManifest, String>;

    fn install(
        &self,
        package: Vec<u8>,
        permissions: Vec<String>,
        reviewed: bool,
        consent: Consent,
    ) -> impl Future<Output = Result<Self::Info, Failure>> + Send;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Origin {
    pub registry: String,
    pub publisher: String,
    pub digest: Option<String>,
}

type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

#[derive(Clone)]
pub struct Registries {
    store: Arc<Store>,
    activation: Arc<tokio::sync::Mutex<()>>,
    oci: Oci,
    owner_key: Option<wordperch_plugins_api::registry::OwnerKey>,
    now: Clock,
    wordperch: Keys,
}

impl std::fmt::Debug for Registries {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Registries")
            .field("oci", &self.oci)
            .finish_non_exhaustive()
    }
}

fn asked_for<'a>(listed: &'a [CatalogEntry], request: &InstallRequest) -> Result<&'a CatalogEntry, Failure> {
    let entry = listed
        .iter()
        .find(|entry| entry.id == request.plugin && entry.version == request.version)
        .ok_or_else(|| {
            Failure::new(
                "registry_plugin_not_found",
                404,
                "The registry no longer lists that version.",
            )
        })?;
    if set(&request.permissions) == set(&entry.permissions) {
        Ok(entry)
    } else {
        Err(Failure::new(
            "permissions_changed",
            409,
            "The plugin now asks for different permissions. Review them again.",
        ))
    }
}

impl Registries {
    pub fn new(store: Arc<Store>) -> Result<Self, Failure> {
        Ok(Self {
            store,
            activation: Arc::default(),
            oci: Oci::new()?,
            owner_key: None,
            wordperch: signing::wordperch_keys(),
            now: Arc::new(|| {
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
            }),
        })
    }

    #[must_use]
    pub fn with_clock(mut self, now: impl Fn() -> i64 + Send + Sync + 'static) -> Self {
        self.now = Arc::new(now);
        self
    }

    #[doc(hidden)]
    #[must_use]
    pub fn allowing_loopback_http_for_tests(mut self) -> Self {
        self.oci = self.oci.allowing_loopback_http_for_tests();
        self
    }

    #[doc(hidden)]
    #[must_use]
    pub fn trusting_for_tests(mut self, wordperch: Keys) -> Self {
        self.wordperch = wordperch;
        self
    }

    pub fn registries(&self) -> Result<RegistryList, Error> {
        Ok(RegistryList {
            registries: self.store.read(|db| rows::registries(db).map_err(Error::from))?,
            default_keys: DEFAULT_REGISTRY_KEYS.len(),
        })
    }

    pub fn add(&self, input: &RegistryInput) -> Result<RegistryOut, Error> {
        let refuse = |code, detail| Error::Refused(Failure::new(code, 422, detail));
        let label = utf16::trim(&input.label);
        if label.is_empty() || utf16::utf16_len(label) > 60 || label.chars().any(utf16::is_iso_control) {
            return Err(refuse("invalid_registry", "Name the registry in 1 to 60 characters."));
        }
        let url = utf16::trim(&input.url);
        if utf16::utf16_len(url) > 2000 || Oci::address(url).is_none() {
            return Err(refuse(
                "invalid_registry",
                "Enter the registry's address, such as ghcr.io/example/plugins.",
            ));
        }
        if input.public_keys.is_empty() || input.public_keys.len() > 5 {
            return Err(refuse("invalid_registry", "Add one to five public keys."));
        }
        let mut keys: Vec<(String, Vec<u8>)> = Vec::new();
        for text in &input.public_keys {
            let raw = signing::decode_key(text).ok_or_else(|| {
                refuse(
                    "invalid_registry_key",
                    "Paste the publisher's cosign public key, a P-256 key in PEM.",
                )
            })?;
            let id = signing::key_id(&raw);
            if keys.iter().all(|(known, _)| *known != id) {
                keys.push((id, raw.to_vec()));
            }
        }
        let registry = RegistryOut {
            id: token()?,
            label: label.to_owned(),
            url: url.to_owned(),
            keys: keys
                .iter()
                .map(|(id, _)| wire::RegistryKeyOut {
                    id: id.clone(),
                    added_at: (self.now)(),
                })
                .collect(),
            added_at: (self.now)(),
        };
        self.store.write(|db| {
            if rows::url_taken(db, &registry.url)? {
                return Err(Error::Refused(Failure::new(
                    "registry_exists",
                    409,
                    "That registry is already added.",
                )));
            }
            rows::insert_registry(db, &registry, &keys)?;
            if let Some(policy) = &input.channel {
                channel::policy::save(db, &registry.id, policy)?;
            }
            if let Some(pull) = &input.access {
                self.save_access(db, &registry, Some(pull))?;
            }
            Ok(())
        })?;
        Ok(registry)
    }

    pub fn remove(&self, id: &str) -> Result<bool, Error> {
        self.store.write(|db| vault::forget(db, id))
    }

    pub async fn listing(&self, id: &str, host: &impl Host, language: Language) -> Result<Listing, Error> {
        let (registry, keys, source) = self.trusted(id).await?;
        let opened = Box::pin(self.resolve(&registry, &source, &keys)).await?;
        let installed: HashMap<String, Installed> = host.plugins().into_iter().map(|p| (p.id.clone(), p)).collect();
        let origins = self.blocking(|db| Ok(rows::installs(db)?)).await?;
        let plugins = opened
            .catalog
            .plugins
            .iter()
            .map(|entry| {
                let current = installed.get(&entry.id);
                let check = assess(
                    entry,
                    &Context {
                        official: self.wordperch.contains_key(&opened.signed_by),
                        shipped: current.is_some() && host.shipped(&entry.id),
                        installed: current,
                        origin: origins.get(&entry.id),
                        registry: &registry.id,
                        language,
                    },
                    |fields| host.listing_problems(fields),
                );
                listing_entry(entry, current, check, &opened.signed_by)
            })
            .collect();
        Ok(Listing {
            name: opened
                .catalog
                .name
                .as_deref()
                .map(|name| utf16::take(name, 80).into_owned()),
            registry,
            plugins,
        })
    }

    pub async fn install<H: Host>(&self, id: &str, request: &InstallRequest, host: &H) -> Result<H::Info, Error> {
        let consent = Consent {
            allow: true,
            how: PluginChangeHow::Owner,
        };
        self.install_with(id, request, host, consent, None).await
    }

    pub async fn install_with<H: Host>(
        &self,
        id: &str,
        request: &InstallRequest,
        host: &H,
        consent: Consent,
        receipt: Option<&str>,
    ) -> Result<H::Info, Error> {
        let _turn = self.activation.lock().await;
        self.recover_pending(host).await?;
        let (registry, keys, source) = self.trusted(id).await?;
        let opened = Box::pin(self.resolve(&registry, &source, &keys)).await?;
        let entry = asked_for(&opened.catalog.plugins, request)?;
        opened.approval(&registry, entry, consent, receipt)?;
        let blocks = self.blocks().await?;
        refuse_blocked(&blocks, &registry.id, entry, &opened.signed_by, None)?;
        let current = host.plugins().into_iter().find(|p| p.id == entry.id);
        let origins = self.blocking(|db| Ok(rows::installs(db)?)).await?;
        let check = assess(
            entry,
            &Context {
                official: self.wordperch.contains_key(&opened.signed_by),
                shipped: current.is_some() && host.shipped(&entry.id),
                installed: current.as_ref(),
                origin: origins.get(&entry.id),
                registry: &registry.id,
                language: Language::English,
            },
            |fields| host.listing_problems(fields),
        );
        if !matches!(check.action, "install" | "update") {
            return Err(refusal(&check).into());
        }
        let download = source.package(&registry.url, entry, &keys).await?;
        if crate::shelf::known(&entry.id).is_some() && !self.wordperch.contains_key(&download.signed_by) {
            return Err(Failure::new(
                "plugin_id_reserved",
                422,
                "The package needs its original publisher's signature.",
            )
            .into());
        }
        refuse_blocked(
            &blocks,
            &registry.id,
            entry,
            &download.signed_by,
            Some(&download.sha256),
        )?;
        let manifest = host
            .manifest(&download.package)
            .map_err(|detail| Failure::new("invalid_plugin", 422, &detail))?;
        if !matches(&manifest, entry) {
            return Err(Failure::new(
                "package_mismatch",
                422,
                "The package says something different from its listing. Nothing was installed.",
            )
            .into());
        }
        if receipt.is_some() && download.signed_by != opened.signed_by {
            return Err(receipt::changed().into());
        }
        let grants = manifest.permissions.clone();
        let mut permissions = manifest.permissions;
        permissions.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
        let row = InstallRow {
            plugin: entry.id.clone(),
            registry: registry.id,
            registry_url: registry.url,
            version: entry.version.clone(),
            sha256: download.sha256,
            key_id: download.signed_by,
            publisher: utf16::take(&entry.publisher, 80).into_owned(),
            permissions_json: serde_json::to_string(&permissions).unwrap_or_else(|_| "[]".into()),
            approved_at: (self.now)(),
            manifest_digest: entry.package.digest.clone(),
        };
        self.activate(host, row, download.package, grants, consent).await
    }

    pub fn uninstalled(&self, plugin: &str, delete_data: bool) -> Result<(), Error> {
        self.store
            .write(|db| rows::uninstalled(db, plugin, delete_data).map_err(Error::from))
    }

    pub fn for_reader(&self, reader: &str, host: &impl Host) -> Result<ReaderPlugins, Error> {
        let (origins, on) = self
            .store
            .read(|db| -> Result<_, Error> { Ok((rows::installs(db)?, rows::choices(db, reader)?)) })?;
        let plugins = host
            .plugins()
            .into_iter()
            .filter(|plugin| plugin.active)
            .filter_map(|plugin| {
                let origin = origins.get(&plugin.id)?;
                Some(ReaderPluginOut {
                    on: on.contains(&plugin.id),
                    publisher: origin.publisher.clone(),
                    id: plugin.id,
                    name: plugin.name,
                    version: plugin.version,
                    description: plugin.description,
                    permissions: plugin.granted,
                })
            })
            .collect();
        Ok(ReaderPlugins { plugins })
    }

    pub fn choose(&self, reader: &str, plugin: &str, on: bool, host: &impl Host) -> Result<ReaderPluginOut, Error> {
        let mut chosen = self
            .for_reader(reader, host)?
            .plugins
            .into_iter()
            .find(|p| p.id == plugin)
            .ok_or_else(|| Failure::new("plugin_not_found", 404, "That plugin isn't available."))?;
        let at = (self.now)();
        self.store
            .write(|db| rows::choose(db, reader, plugin, on, at).map_err(Error::from))?;
        chosen.on = on;
        Ok(chosen)
    }

    pub fn gate(&self, owner: bool, reader: Option<&str>) -> Result<Gate, Error> {
        self.store.read(|db| -> Result<_, Error> {
            let registry: HashSet<String> = rows::installs(db)?.into_keys().collect();
            let everything = registry.is_empty() || owner;
            let on = match reader {
                Some(reader) if !everything => rows::choices(db, reader)?,
                _ => HashSet::new(),
            };
            Ok(Gate::new(everything, registry, on))
        })
    }

    async fn blocking<T: Send + 'static>(
        &self,
        read: impl FnOnce(&Connection) -> Result<T, Error> + Send + 'static,
    ) -> Result<T, Error> {
        let store = Arc::clone(&self.store);
        tokio::task::spawn_blocking(move || store.read(read))
            .await
            .map_err(|_| Failure::new("storage_unavailable", 503, "The database didn't answer."))?
    }

    async fn blocking_write(
        &self,
        write: impl FnOnce(&Connection) -> Result<(), Error> + Send + 'static,
    ) -> Result<(), Error> {
        let store = Arc::clone(&self.store);
        tokio::task::spawn_blocking(move || store.write(|db| write(db)))
            .await
            .map_err(|_| Failure::new("storage_unavailable", 503, "The database didn't answer."))?
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct InstallRow {
    plugin: String,
    registry: String,
    registry_url: String,
    version: String,
    sha256: String,
    key_id: String,
    publisher: String,
    permissions_json: String,
    approved_at: i64,
    manifest_digest: String,
}

impl InstallRow {
    fn as_row(&self) -> rows::Install<'_> {
        rows::Install {
            plugin: &self.plugin,
            registry: &self.registry,
            registry_url: &self.registry_url,
            version: &self.version,
            sha256: &self.sha256,
            key_id: &self.key_id,
            publisher: &self.publisher,
            permissions_json: &self.permissions_json,
            approved_at: self.approved_at,
            manifest_digest: &self.manifest_digest,
        }
    }
}

fn matches(manifest: &PackageManifest, entry: &CatalogEntry) -> bool {
    manifest.id == entry.id
        && manifest.version == entry.version
        && set(&manifest.permissions) == set(&entry.permissions)
}

fn refuse_blocked(
    blocks: &Blocks,
    registry: &str,
    entry: &CatalogEntry,
    key: &str,
    sha256: Option<&str>,
) -> Result<(), Failure> {
    let subject = Subject {
        id: &entry.id,
        version: &entry.version,
        sha256,
        registry: Some(registry),
        key: Some(key),
    };
    blocks.why(&subject).map_or(Ok(()), |why| Err(blocked(&why)))
}

fn registry_and_keys(db: &Connection, id: &str, mut keys: Keys) -> Result<(RegistryOut, Keys), Error> {
    let registry = rows::registries(db)?
        .into_iter()
        .find(|registry| registry.id == id)
        .ok_or_else(|| Failure::new("registry_not_found", 404, "That registry isn't added."))?;
    keys.extend(rows::keys(db, id)?);
    Ok((registry, keys))
}

fn refusal(check: &Check) -> Failure {
    let code = check.code.unwrap_or("plugin_installed");
    let status = if matches!(code, "plugin_api_mismatch" | "invalid_listing") {
        422
    } else {
        409
    };
    Failure::new(
        code,
        status,
        check.problem.as_deref().unwrap_or("That version is already installed."),
    )
}

fn listing_entry(entry: &CatalogEntry, installed: Option<&Installed>, check: Check, signed_by: &str) -> ListingEntry {
    let new_permissions = installed.map_or_else(Vec::new, |installed| {
        let granted = set(&installed.granted);
        entry
            .permissions
            .iter()
            .filter(|p| !granted.contains(p.as_str()))
            .cloned()
            .collect()
    });
    ListingEntry {
        id: entry.id.clone(),
        name: utf16::take(&entry.name, 60).into_owned(),
        version: entry.version.clone(),
        description: utf16::take(&entry.description, 400).into_owned(),
        publisher: utf16::take(&entry.publisher, 80).into_owned(),
        permissions: entry.permissions.clone(),
        new_permissions,
        signed_by: Some(signed_by.to_owned()),
        compatible: check.compatible,
        installed: installed.map(|installed| installed.version.clone()),
        action: check.action.to_owned(),
        problem: check.problem,
    }
}

fn set(items: &[String]) -> HashSet<&str> {
    items.iter().map(String::as_str).collect()
}

fn token() -> Result<String, Failure> {
    let mut bytes = [0u8; 9];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| Failure::new("random_unavailable", 500, "The server couldn't make an id."))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}
