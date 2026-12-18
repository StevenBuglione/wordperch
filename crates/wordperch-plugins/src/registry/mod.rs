//! The owner's plugin registries, their listings, installs from them, and each reader's choice to use what was
//! approved (Kotlin `PluginRegistries`, #95). Slice 3 of M9 (#269), built before its routes (slice 6).
//!
//! A registry is a static index (`wordperch-registry-1`) at an HTTPS address, and the ed25519 keys whose signatures
//! the owner trusts for it. [`Registries`] reads and writes the same rows as Kotlin (`V63__plugin_registries.sql`), so
//! either server reads what the other wrote. It needs the plugin host for what is installed and to install: the
//! [`Host`] trait, which the host implements.
//!
//! Plain HTTP is refused everywhere except to loopback in tests ([`Registries::allowing_loopback_http_for_tests`],
//! which no setting reaches), as Kotlin's `allowLoopbackHttp`.

mod assess;
mod fetch;
mod rows;
pub mod wire;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::rand::{SecureRandom as _, SystemRandom};
use serde::Serialize;
use sha2::{Digest as _, Sha256};
use wordperch_crypto::tokens::{same, to_hex};
use wordperch_domain::kotlin;
use wordperch_store::{Connection, Store, StoreError};

pub use assess::compare_versions;
use assess::{Check, Context, assess};
use fetch::Fetcher;
use wire::{
    InstallRequest, Listing, ListingEntry, ReaderPluginOut, ReaderPlugins, RegistryEntry, RegistryInput, RegistryList,
    RegistryOut,
};

use crate::signing;

/// The index format a registry serves.
pub const FORMAT: &str = "wordperch-registry-1";
/// The plugin API this host provides, as `(major, minor)`: `wordperch:plugin@2.0.0`.
pub const API: (u32, u32) = (2, 0);
/// The largest package downloaded: 64 MiB, as `PluginArchive.MAX_BYTES`.
pub const MAX_PACKAGE: u64 = 64 * 1024 * 1024;
/// WordPerch's own registry keys, trusted for packages from any registry the owner adds. Empty until WordPerch runs a
/// registry; then its public key ships here, base64 like the keys owners paste (`DEFAULT_REGISTRY_KEYS`).
pub const DEFAULT_REGISTRY_KEYS: &[&str] = &[];

/// A refusal an owner or reader can act on, answered as `{"code","detail"}` with [`Failure::status`]
/// (`RegistryFailure`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Failure {
    pub code: &'static str,
    #[serde(skip)]
    pub status: u16,
    pub detail: String,
}

impl Failure {
    pub fn new(code: &'static str, status: u16, detail: &str) -> Self {
        Self {
            code,
            status,
            detail: detail.to_owned(),
        }
    }
}

/// Why a registry call failed: a refusal, or the database.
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

impl From<wordperch_store::rusqlite::Error> for Error {
    fn from(error: wordperch_store::rusqlite::Error) -> Self {
        Self::Store(error.into())
    }
}

/// An installed plugin as the registry needs it (from Kotlin's `PluginInfo`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    /// The permissions the owner approved.
    pub granted: Vec<String>,
    /// Whether it runs now (`PluginStatus.ACTIVE`).
    pub active: bool,
    /// The package file's SHA-256, lowercase hex, when the host knows it.
    pub sha256: Option<String>,
}

/// A listing's fields, checked as a manifest's would be.
#[derive(Debug, Clone, Copy)]
pub struct ListingFields<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub version: &'a str,
    pub description: &'a str,
    /// The manifest's `author`.
    pub publisher: &'a str,
    pub permissions: &'a [String],
}

/// What the registry compares between a downloaded package and its listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageManifest {
    pub id: String,
    pub version: String,
    pub permissions: Vec<String>,
}

/// What the registry needs from the plugin host.
pub trait Host: Sync {
    /// The installed plugin as the host describes it (Kotlin `PluginInfo`), which an install answers with.
    type Info: Send;

    /// Every installed plugin (`host.list()`).
    fn plugins(&self) -> Vec<Installed>;

    /// The problems the host's manifest check finds in a listing's fields, as if they were a manifest of this plugin
    /// API (`PluginManifest(...).problems()`); empty when there are none.
    fn listing_problems(&self, listing: &ListingFields<'_>) -> Vec<String>;

    /// The manifest of a downloaded package, or why it isn't a plugin (`InvalidPlugin`'s message).
    fn manifest(&self, package: &[u8]) -> Result<PackageManifest, String>;

    /// Installs the package, then approves exactly `permissions` (`host.install`, then `host.approve`).
    fn install(
        &self,
        package: Vec<u8>,
        permissions: Vec<String>,
    ) -> impl Future<Output = Result<Self::Info, Failure>> + Send;
}

/// Where a registry plugin came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Origin {
    pub registry: String,
    pub publisher: String,
}

/// Which plugins may serve one caller (`gate`): everything the owner installed directly and, of the plugins from a
/// registry, only those the reader turned on. The owner sees every plugin.
#[derive(Debug, Clone)]
pub struct Gate {
    everything: bool,
    registry: HashSet<String>,
    on: HashSet<String>,
}

impl Gate {
    /// Whether `plugin` may serve the caller.
    pub fn serves(&self, plugin: &str) -> bool {
        self.everything || !self.registry.contains(plugin) || self.on.contains(plugin)
    }
}

type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

/// The registries, over the shared database.
#[derive(Clone)]
pub struct Registries {
    store: Arc<Store>,
    fetcher: Fetcher,
    now: Clock,
}

impl std::fmt::Debug for Registries {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Registries")
            .field("fetcher", &self.fetcher)
            .finish_non_exhaustive()
    }
}

impl Registries {
    /// Registries over `store`, fetching over HTTPS only.
    pub fn new(store: Arc<Store>) -> Result<Self, Failure> {
        Ok(Self {
            store,
            fetcher: Fetcher::new()?,
            now: Arc::new(|| {
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
            }),
        })
    }

    /// The same, with this clock in epoch seconds.
    #[must_use]
    pub fn with_clock(mut self, now: impl Fn() -> i64 + Send + Sync + 'static) -> Self {
        self.now = Arc::new(now);
        self
    }

    /// Tests only: also allows plain HTTP to loopback, for the stand-in registry. No setting reaches this.
    #[doc(hidden)]
    #[must_use]
    pub fn allowing_loopback_http_for_tests(mut self) -> Self {
        self.fetcher.loopback_http = true;
        self
    }

    /// Every registry, oldest first, and how many shipped keys are trusted (`registries`).
    pub fn registries(&self) -> Result<RegistryList, Error> {
        Ok(RegistryList {
            registries: self.store.read(|db| rows::registries(db).map_err(Error::from))?,
            default_keys: DEFAULT_REGISTRY_KEYS.len(),
        })
    }

    /// Adds a registry and its keys (`add`).
    pub fn add(&self, input: &RegistryInput) -> Result<RegistryOut, Error> {
        let refuse = |code, detail| Error::Refused(Failure::new(code, 422, detail));
        let label = kotlin::trim(&input.label);
        if label.is_empty() || kotlin::utf16_len(label) > 60 || label.chars().any(kotlin::is_iso_control) {
            return Err(refuse("invalid_registry", "Name the registry in 1 to 60 characters."));
        }
        let url = kotlin::trim(&input.url);
        if kotlin::utf16_len(url) > 2000 || !self.fetcher.allowed(url) {
            return Err(refuse(
                "invalid_registry",
                "The index address must start with https://.",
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
                    "A public key is 32 bytes of ed25519, in base64.",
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
            Ok(())
        })?;
        Ok(registry)
    }

    /// Forgets a registry and its keys (`remove`). Plugins installed from it keep running; they can't be updated
    /// from it.
    pub fn remove(&self, id: &str) -> Result<bool, Error> {
        self.store
            .write(|db| rows::remove_registry(db, id).map_err(Error::from))
    }

    /// What a registry lists now, with whether each package may be installed here and why not (`listing`).
    pub async fn listing(&self, id: &str, host: &impl Host) -> Result<Listing, Error> {
        let (registry, keys) = self
            .blocking({
                let id = id.to_owned();
                move |db| registry_and_keys(db, &id)
            })
            .await?;
        let index = self.fetcher.index(&registry.url).await?;
        let installed: HashMap<String, Installed> = host.plugins().into_iter().map(|p| (p.id.clone(), p)).collect();
        let origins = self.blocking(|db| Ok(rows::installs(db)?)).await?;
        let plugins = index
            .plugins
            .iter()
            .map(|entry| {
                let current = installed.get(&entry.id);
                let check = assess(
                    entry,
                    &Context {
                        keys: &keys,
                        installed: current,
                        origin: origins.get(&entry.id),
                        registry: &registry.id,
                    },
                    |fields| host.listing_problems(fields),
                );
                listing_entry(entry, current, check)
            })
            .collect();
        Ok(Listing {
            name: index.name.as_deref().map(|name| kotlin::take(name, 80).into_owned()),
            registry,
            plugins,
        })
    }

    /// Installs or updates `request`'s package after checking it end to end, and approves exactly the permissions
    /// the owner saw (`install`). Nothing runs before every check has passed.
    pub async fn install<H: Host>(&self, id: &str, request: &InstallRequest, host: &H) -> Result<H::Info, Error> {
        let (registry, keys) = self
            .blocking({
                let id = id.to_owned();
                move |db| registry_and_keys(db, &id)
            })
            .await?;
        let index = self.fetcher.index(&registry.url).await?;
        let entry = index
            .plugins
            .iter()
            .find(|entry| entry.id == request.plugin && entry.version == request.version)
            .ok_or_else(|| {
                Failure::new(
                    "registry_plugin_not_found",
                    404,
                    "The registry no longer lists that version.",
                )
            })?;
        if set(&request.permissions) != set(&entry.permissions) {
            return Err(Failure::new(
                "permissions_changed",
                409,
                "The plugin now asks for different permissions. Review them again.",
            )
            .into());
        }
        let current = host.plugins().into_iter().find(|p| p.id == entry.id);
        let origins = self.blocking(|db| Ok(rows::installs(db)?)).await?;
        let check = assess(
            entry,
            &Context {
                keys: &keys,
                installed: current.as_ref(),
                origin: origins.get(&entry.id),
                registry: &registry.id,
            },
            |fields| host.listing_problems(fields),
        );
        if !matches!(check.action, "install" | "update") {
            return Err(refusal(&check).into());
        }
        let (package, digest) = self.download(&registry, entry).await?;
        let manifest = host
            .manifest(&package)
            .map_err(|detail| Failure::new("invalid_plugin", 422, &detail))?;
        if manifest.id != entry.id
            || manifest.version != entry.version
            || set(&manifest.permissions) != set(&entry.permissions)
        {
            return Err(Failure::new(
                "package_mismatch",
                422,
                "The package says something different from its listing. Nothing was installed.",
            )
            .into());
        }
        let info = host.install(package, manifest.permissions.clone()).await?;
        let mut permissions = manifest.permissions;
        permissions.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
        let row = InstallRow {
            plugin: entry.id.clone(),
            registry: registry.id,
            registry_url: registry.url,
            version: entry.version.clone(),
            sha256: digest,
            key_id: check.signed_by.unwrap_or_default(),
            publisher: kotlin::take(&entry.publisher, 80).into_owned(),
            permissions_json: serde_json::to_string(&permissions).unwrap_or_else(|_| "[]".into()),
            approved_at: (self.now)(),
        };
        self.blocking_write(move |db| rows::upsert_install(db, &row.as_row()).map_err(Error::from))
            .await?;
        Ok(info)
    }

    /// The package's bytes, at most its listed size, and their digest, which must be the one the registry signed.
    async fn download(&self, registry: &RegistryOut, entry: &RegistryEntry) -> Result<(Vec<u8>, String), Failure> {
        let url = fetch::resolve(&registry.url, &entry.package.url)?;
        let limit = u64::try_from(entry.package.size).unwrap_or(0).min(MAX_PACKAGE);
        let package = self.fetcher.fetch(&url, limit).await?;
        let digest = to_hex(&Sha256::digest(&package));
        if !same(digest.as_bytes(), entry.package.sha256.to_lowercase().as_bytes()) {
            return Err(Failure::new(
                "package_tampered",
                422,
                "The download doesn't match the digest the registry signed. Nothing was installed.",
            ));
        }
        Ok((package, digest))
    }

    /// After the owner uninstalls a plugin: its origin goes, and readers' choices go only with its data
    /// (`uninstalled`).
    pub fn uninstalled(&self, plugin: &str, delete_data: bool) -> Result<(), Error> {
        self.store
            .write(|db| rows::uninstalled(db, plugin, delete_data).map_err(Error::from))
    }

    /// Plugins from a registry that the owner approved and that run now, with whether `reader` turned each on
    /// (`forReader`).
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

    /// Turns a registry plugin on or off for `reader` (`choose`).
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

    /// Which plugins may serve a caller: the owner, or the reader (a display's reader for a display), or nobody
    /// (`gate`).
    pub fn gate(&self, owner: bool, reader: Option<&str>) -> Result<Gate, Error> {
        self.store.read(|db| -> Result<_, Error> {
            let registry: HashSet<String> = rows::installs(db)?.into_keys().collect();
            let everything = registry.is_empty() || owner;
            let on = match reader {
                Some(reader) if !everything => rows::choices(db, reader)?,
                _ => HashSet::new(),
            };
            Ok(Gate {
                everything,
                registry,
                on,
            })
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

/// The owned `plugin_registry_install` row, moved to the writer.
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
        }
    }
}

/// A registry and the keys trusted for it: the shipped keys, then its own (`registry`).
fn registry_and_keys(db: &Connection, id: &str) -> Result<(RegistryOut, BTreeMap<String, Vec<u8>>), Error> {
    let registry = rows::registries(db)?
        .into_iter()
        .find(|registry| registry.id == id)
        .ok_or_else(|| Failure::new("registry_not_found", 404, "That registry isn't added."))?;
    let mut keys: BTreeMap<String, Vec<u8>> = DEFAULT_REGISTRY_KEYS
        .iter()
        .filter_map(|text| signing::decode_key(text))
        .map(|raw| (signing::key_id(&raw), raw.to_vec()))
        .collect();
    keys.extend(rows::keys(db, id)?);
    Ok((registry, keys))
}

/// The refusal for an entry that can't be installed: 422 for what the listing itself gets wrong, 409 otherwise.
fn refusal(check: &Check) -> Failure {
    let code = check.code.unwrap_or("plugin_installed");
    let status = if matches!(code, "package_unsigned" | "plugin_api_mismatch" | "invalid_listing") {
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

fn listing_entry(entry: &RegistryEntry, installed: Option<&Installed>, check: Check) -> ListingEntry {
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
        name: kotlin::take(&entry.name, 60).into_owned(),
        version: entry.version.clone(),
        description: kotlin::take(&entry.description, 400).into_owned(),
        publisher: kotlin::take(&entry.publisher, 80).into_owned(),
        permissions: entry.permissions.clone(),
        new_permissions,
        signed_by: check.signed_by,
        compatible: check.compatible,
        installed: installed.map(|installed| installed.version.clone()),
        action: check.action.to_owned(),
        problem: check.problem,
    }
}

fn set(items: &[String]) -> HashSet<&str> {
    items.iter().map(String::as_str).collect()
}

/// A registry's id: 9 random bytes in unpadded base64url (`token`).
fn token() -> Result<String, Failure> {
    let mut bytes = [0u8; 9];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| Failure::new("random_unavailable", 500, "The server couldn't make an id."))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}
