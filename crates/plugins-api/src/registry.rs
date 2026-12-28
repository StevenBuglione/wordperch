pub mod wire;

use std::collections::HashSet;
use std::future::Future;
use std::sync::Arc;

use serde::Serialize;
use wordperch_contract::types::PluginInfo;
use wordperch_core::db::Db;
use wordperch_core::language::Language;

use wire::{InstallRequest, Listing, ReaderPluginOut, ReaderPlugins, RegistryInput, RegistryList, RegistryOut};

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

#[derive(Debug, thiserror::Error)]
pub enum Error<F> {
    #[error("{} ({}): {}", .0.code, .0.status, .0.detail)]
    Refused(Failure),
    #[error(transparent)]
    Store(F),
}

#[derive(Debug, Clone)]
pub struct Gate {
    everything: bool,
    registry: HashSet<String>,
    on: HashSet<String>,
}

impl Gate {
    pub fn new(everything: bool, registry: HashSet<String>, on: HashSet<String>) -> Self {
        Self {
            everything,
            registry,
            on,
        }
    }

    pub fn serves(&self, plugin: &str) -> bool {
        self.everything || !self.registry.contains(plugin) || self.on.contains(plugin)
    }
}

pub type OwnerKey = Arc<dyn Fn() -> Option<Arc<wordperch_crypto::tink::Aead>> + Send + Sync>;

pub trait Registries<D: Db>: std::fmt::Debug + Clone + Send + Sync + Sized + 'static {
    type Host;

    fn new(store: Arc<D::Store>) -> Result<Self, Failure>;

    #[must_use]
    fn with_owner_key(self, key: OwnerKey) -> Self;

    fn change_access(
        &self,
        id: &str,
        input: Option<&wordperch_contract::types::PluginPullAccess>,
    ) -> Result<(), Error<D::Failure>>;

    fn registries(&self) -> Result<RegistryList, Error<D::Failure>>;

    fn add(&self, input: &RegistryInput) -> Result<RegistryOut, Error<D::Failure>>;

    fn remove(&self, id: &str) -> Result<bool, Error<D::Failure>>;

    fn listing(
        &self,
        id: &str,
        host: &Self::Host,
        language: Language,
    ) -> impl Future<Output = Result<Listing, Error<D::Failure>>> + Send;

    fn install(
        &self,
        id: &str,
        request: &InstallRequest,
        host: &Self::Host,
    ) -> impl Future<Output = Result<PluginInfo, Error<D::Failure>>> + Send;

    fn uninstalled(&self, plugin: &str, delete_data: bool) -> Result<(), Error<D::Failure>>;

    fn for_reader(&self, reader: &str, host: &Self::Host) -> Result<ReaderPlugins, Error<D::Failure>>;

    fn choose(
        &self,
        reader: &str,
        plugin: &str,
        on: bool,
        host: &Self::Host,
    ) -> Result<ReaderPluginOut, Error<D::Failure>>;

    fn gate(&self, owner: bool, reader: Option<&str>) -> Result<Gate, Error<D::Failure>>;
}
