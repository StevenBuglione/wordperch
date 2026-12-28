use std::collections::BTreeSet;
use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use wordperch_backup_storage_api::{Failure as StorageFailure, Place, Storage};
use wordperch_contract::types::{
    MarketplaceGet, PluginChange, PluginChangeHow, PluginDeveloper, PluginInfo, PluginNeed, PluginUpdate,
    PluginUpdateKind,
};
use wordperch_core::language::Language;
use wordperch_plugins_api::folders::{Lent, Overview};
use wordperch_plugins_api::host::{
    Inspected, NextChange, Plugged, PluginPlayer, PluginSpeaker, PluginVideo, VoiceFormat,
};
use wordperch_plugins_api::library::{Caller, Library};
use wordperch_plugins_api::market::{Changed, Connector, Decision, Offers, Setup, ShelfSource};
use wordperch_plugins_api::registry::Gate;
use wordperch_plugins_api::registry::wire::{
    InstallRequest, Listing, ReaderPluginOut, ReaderPlugins, RegistryInput, RegistryList, RegistryOut,
};
use wordperch_plugins_api::running::CallError;
use wordperch_plugins_api::types::{
    BookQuery, Contributions, MetadataCandidate, Request, Response, ViewAction, ViewRequest,
};
use wordperch_sources_api::source::Source as FactSource;
use wordperch_store::{Sqlite, Store};

use crate::bindings::wordperch::plugin::types;
use crate::folders::Shared;
use crate::host::{Host, HostError, Options};
use crate::imports::Services;
use crate::market::Market;
use crate::package::InvalidPlugin;
use crate::registry::{self, Failure, Registries};
use crate::reviewed::Developer;
use crate::running::Running;

type Plain = wordperch_plugins_api::host::HostError<wordperch_store::Error>;
type Refused = wordperch_plugins_api::registry::Error<wordperch_store::Error>;

fn after(mut told: tokio::sync::watch::Receiver<u64>, seen: Option<u64>) -> NextChange {
    Box::pin(async move {
        let next = told.wait_for(|now| Some(*now) != seen).await;
        next.ok().map(|now| *now)
    })
}

impl From<HostError> for Plain {
    fn from(error: HostError) -> Self {
        match error {
            HostError::NotFound => Self::NotFound,
            HostError::Invalid(reason) => Self::Invalid(reason),
            HostError::Package(invalid) => Self::Package(invalid),
            HostError::Store(store) => Self::Store(wordperch_store::Error::Store(store)),
            HostError::Io(io) => Self::Io(io),
        }
    }
}

impl From<registry::Error> for Refused {
    fn from(error: registry::Error) -> Self {
        match error {
            registry::Error::Refused(failure) => Self::Refused(failure),
            registry::Error::Store(store) => Self::Store(wordperch_store::Error::Store(store)),
        }
    }
}

impl wordperch_plugins_api::host::Host<Sqlite> for Host {
    type Running = Running;
    type Provider = crate::library_provider::WasmLibraryProvider;
    #[inline]
    async fn library_provider(&self, id: &str, base: &str, ca: Option<&std::path::Path>) -> Option<Self::Provider> {
        self.open_provider(id, base, ca).await
    }
    #[inline]
    fn backup_storage(&self, id: &str, place: &Place) -> Result<Arc<dyn Storage>, StorageFailure> {
        let storage: Arc<dyn Storage> = Arc::new(self.plugin_storage(id, place)?);
        Ok(storage)
    }
    #[inline]
    fn looks_up(&self, id: &str) -> Vec<String> {
        Self::looks_up(self, id)
    }

    fn sources(&self) -> Vec<Arc<dyn FactSource>> {
        self.running().iter().filter_map(|running| running.source()).collect()
    }

    #[inline]
    fn voices(&self) -> Vec<Plugged> {
        Self::voices(self)
    }

    #[inline]
    fn voice_format(&self, id: &str) -> Option<VoiceFormat> {
        Self::voice_format(self, id)
    }

    fn speakers(&self) -> Vec<PluginSpeaker> {
        self.running().iter().filter_map(Running::speaker).collect()
    }

    fn music(&self, reader: &str) -> Vec<PluginPlayer> {
        self.running()
            .iter()
            .filter_map(|running| running.player(reader))
            .collect()
    }

    fn video(&self) -> Vec<PluginVideo> {
        self.running().iter().filter_map(Running::video).collect()
    }
    type Services = Services;

    fn services(store: Arc<Store>, library: Option<Arc<dyn Library>>, folders: Lent) -> Result<Services, String> {
        let mut services = Services::new(store).map_err(|e| e.to_string())?;
        if let Some(library) = library {
            services.library = library;
        }
        services.folders = Arc::new(Shared::new(folders.root).never_lending(folders.never));
        Ok(services)
    }

    #[inline]
    fn open(folder: PathBuf, services: Services) -> Result<Self, Plain> {
        Self::new(folder, services, Options::from_env()).map_err(Into::into)
    }

    #[inline]
    async fn reconcile(&self) -> Result<Vec<PluginInfo>, Plain> {
        Self::reconcile(self).await.map_err(Into::into)
    }

    #[inline]
    fn watch(&self) {
        Self::watch(self);
    }

    fn next_change(&self, seen: Option<u64>) -> NextChange {
        after(self.changes(), seen)
    }

    fn next_films(&self, seen: u64) -> NextChange {
        after(self.films(), Some(seen))
    }

    #[inline]
    fn close(&self) -> impl Future<Output = ()> + Send {
        Self::close(self)
    }

    #[inline]
    async fn inspect(&self, bytes: Arc<[u8]>) -> Result<Inspected, InvalidPlugin> {
        Self::inspect(self, bytes).await.map(|package| Inspected {
            name: package.manifest.name.clone(),
            version: package.manifest.version.clone(),
            permissions: package.manifest.permissions.clone(),
            id: package.manifest.id,
            sha256: package.sha256,
        })
    }

    #[inline]
    fn developer(&self) -> Result<PluginDeveloper, Plain> {
        let Developer { on, kept } = Self::developer(self).map_err(HostError::from)?;
        Ok(PluginDeveloper { on, kept })
    }

    #[inline]
    async fn set_developer(&self, on: bool) -> Result<(), Plain> {
        Self::set_developer(self, on).await.map_err(Into::into)
    }

    #[inline]
    fn list(&self) -> Result<Vec<PluginInfo>, Plain> {
        Self::list(self).map_err(Into::into)
    }

    #[inline]
    fn list_in(&self, language: Language) -> Result<Vec<PluginInfo>, Plain> {
        Self::list_in(self, language).map_err(Into::into)
    }

    fn info(&self, id: &str) -> Result<Option<PluginInfo>, Plain> {
        Self::info(self, id).map_err(Into::into)
    }

    #[inline]
    async fn install(&self, bytes: Arc<[u8]>) -> Result<PluginInfo, Plain> {
        Self::install(self, bytes).await.map_err(Into::into)
    }

    #[inline]
    async fn approve(&self, id: &str, permissions: &[String]) -> Result<PluginInfo, Plain> {
        Self::approve(self, id, permissions).await.map_err(Into::into)
    }

    #[inline]
    async fn set_enabled(&self, id: &str, enabled: bool) -> Result<PluginInfo, Plain> {
        Self::set_enabled(self, id, enabled).await.map_err(Into::into)
    }

    #[inline]
    async fn configure(&self, id: &str, values: &[(String, String)]) -> Result<PluginInfo, Plain> {
        Self::configure(self, id, values).await.map_err(Into::into)
    }

    #[inline]
    async fn uninstall(&self, id: &str, keep_data: bool) -> Result<bool, Plain> {
        Self::uninstall(self, id, keep_data).await.map_err(Into::into)
    }

    #[inline]
    fn folders(&self, id: &str, language: Language) -> Result<Option<Overview>, Plain> {
        Self::folders(self, id, language).map_err(Plain::Store)
    }

    #[inline]
    fn choose_folder(&self, id: &str, directory: &str) -> Result<(), Plain> {
        Self::choose_folder(self, id, directory).map_err(Plain::Store)
    }

    #[inline]
    fn remove_folder(&self, id: &str, folder: &str) -> Result<(), Plain> {
        Self::remove_folder(self, id, folder).map_err(Plain::Store)
    }

    #[inline]
    fn look_again(&self, id: &str) -> Result<(), Plain> {
        Self::look_again(self, id).map_err(Plain::Store)
    }

    #[inline]
    fn running(&self) -> Vec<Arc<Running>> {
        Self::running(self)
    }

    #[inline]
    fn plugin(&self, id: &str) -> Option<Arc<Running>> {
        Self::plugin(self, id)
    }
}

impl wordperch_plugins_api::running::Running for Running {
    #[inline]
    fn id(&self) -> &str {
        Self::id(self)
    }

    #[inline]
    fn name(&self) -> &str {
        Self::name(self)
    }

    #[inline]
    fn granted(&self) -> &BTreeSet<String> {
        Self::granted(self)
    }

    #[inline]
    fn contributions(&self) -> &Contributions {
        Self::contributions(self)
    }

    #[inline]
    async fn handle(&self, caller: &Caller, request: Request, limit: Duration) -> Result<Response, CallError> {
        Self::handle(self, caller, request.into(), limit).await.map(Into::into)
    }

    #[inline]
    fn render(
        &self,
        caller: &Caller,
        view: &str,
        request: ViewRequest,
        limit: Duration,
    ) -> impl Future<Output = Result<Option<String>, CallError>> + Send {
        Self::render(self, caller, view, request.into(), limit)
    }

    #[inline]
    fn act(
        &self,
        caller: &Caller,
        view: &str,
        action: ViewAction,
        limit: Duration,
    ) -> impl Future<Output = Result<Option<String>, CallError>> + Send {
        Self::act(self, caller, view, action.into(), limit)
    }

    #[inline]
    async fn lookup(
        &self,
        source: &str,
        query: &BookQuery,
        limit: Duration,
    ) -> Result<Vec<MetadataCandidate>, CallError> {
        let query = types::BookQuery::from(query);
        Self::lookup(self, source, &query, limit)
            .await
            .map(|found| found.into_iter().map(Into::into).collect())
    }

    #[inline]
    fn ready(
        &self,
        caller: &Caller,
        assistant: &str,
        limit: Duration,
    ) -> impl Future<Output = Result<bool, CallError>> + Send {
        Self::ready(self, caller, assistant, limit)
    }
}

impl wordperch_plugins_api::registry::Registries<Sqlite> for Registries {
    type Host = Host;

    #[inline]
    fn new(store: Arc<Store>) -> Result<Self, Failure> {
        Self::new(store)
    }

    #[inline]
    fn with_owner_key(self, key: wordperch_plugins_api::registry::OwnerKey) -> Self {
        Self::with_owner_key(self, key)
    }

    #[inline]
    fn change_access(
        &self,
        id: &str,
        input: Option<&wordperch_contract::types::PluginPullAccess>,
    ) -> Result<(), Refused> {
        Self::change_access(self, id, input).map_err(Into::into)
    }

    #[inline]
    fn registries(&self) -> Result<RegistryList, Refused> {
        Self::registries(self).map_err(Into::into)
    }

    #[inline]
    fn add(&self, input: &RegistryInput) -> Result<RegistryOut, Refused> {
        Self::add(self, input).map_err(Into::into)
    }

    #[inline]
    fn remove(&self, id: &str) -> Result<bool, Refused> {
        Self::remove(self, id).map_err(Into::into)
    }

    #[inline]
    async fn listing(&self, id: &str, host: &Host, language: Language) -> Result<Listing, Refused> {
        Self::listing(self, id, host, language).await.map_err(Into::into)
    }

    #[inline]
    async fn install(&self, id: &str, request: &InstallRequest, host: &Host) -> Result<PluginInfo, Refused> {
        Self::install(self, id, request, host).await.map_err(Into::into)
    }

    #[inline]
    fn uninstalled(&self, plugin: &str, delete_data: bool) -> Result<(), Refused> {
        Self::uninstalled(self, plugin, delete_data).map_err(Into::into)
    }

    #[inline]
    fn for_reader(&self, reader: &str, host: &Host) -> Result<ReaderPlugins, Refused> {
        Self::for_reader(self, reader, host).map_err(Into::into)
    }

    #[inline]
    fn choose(&self, reader: &str, plugin: &str, on: bool, host: &Host) -> Result<ReaderPluginOut, Refused> {
        Self::choose(self, reader, plugin, on, host).map_err(Into::into)
    }

    #[inline]
    fn gate(&self, owner: bool, reader: Option<&str>) -> Result<Gate, Refused> {
        Self::gate(self, owner, reader).map_err(Into::into)
    }
}

impl wordperch_plugins_api::market::Market<Sqlite> for Market {
    type Host = Host;
    type Registries = Registries;

    #[inline]
    fn new(store: Arc<Store>, host: Host, registries: Registries, shelf: ShelfSource) -> Self {
        Self::new(store, host, registries, shelf)
    }

    #[inline]
    fn connectors(&self) -> Result<Vec<Connector>, Refused> {
        Ok(Self::connectors(self))
    }

    #[inline]
    async fn offers(&self, language: Language) -> Result<Offers, Refused> {
        Self::offers(self, language).await.map_err(Into::into)
    }

    #[inline]
    async fn get(&self, id: &str, request: &MarketplaceGet, how: PluginChangeHow) -> Result<PluginInfo, Refused> {
        Self::get(self, id, request, how).await.map_err(Into::into)
    }

    #[inline]
    async fn updates(&self, language: Language) -> Result<Vec<PluginUpdate>, Refused> {
        Self::updates(self, language).await.map_err(Into::into)
    }

    #[inline]
    fn recent(&self) -> Result<Vec<PluginChange>, Refused> {
        Self::recent(self).map_err(Into::into)
    }

    #[inline]
    async fn go_back(&self, id: &str) -> Result<PluginInfo, Refused> {
        Self::go_back(self, id).await.map_err(Into::into)
    }

    #[inline]
    fn automatic(&self) -> Result<bool, Refused> {
        Self::automatic(self).map_err(Into::into)
    }

    #[inline]
    fn set_automatic(&self, on: bool) -> Result<(), Refused> {
        Self::set_automatic(self, on).map_err(Into::into)
    }

    #[inline]
    fn decision(&self, kind: PluginUpdateKind, id: &str, version: &str) -> Result<Option<Decision>, Refused> {
        Self::decision(self, kind, id, version).map_err(Into::into)
    }

    #[inline]
    fn decide(
        &self,
        kind: PluginUpdateKind,
        id: &str,
        version: &str,
        decision: Option<Decision>,
    ) -> Result<(), Refused> {
        Self::decide(self, kind, id, version, decision).map_err(Into::into)
    }

    #[inline]
    fn note(&self, change: &Changed) -> Result<(), Refused> {
        Self::note(self, change).map_err(Into::into)
    }

    #[inline]
    fn setups(&self) -> Result<Vec<Setup>, Refused> {
        Self::setups(self).map_err(Into::into)
    }

    #[inline]
    fn save_setup(&self, setup: &Setup) -> Result<(), Refused> {
        Self::save_setup(self, setup).map_err(Into::into)
    }

    #[inline]
    fn forget_setup(&self, plugin: &str) -> Result<(), Refused> {
        Self::forget_setup(self, plugin).map_err(Into::into)
    }

    #[inline]
    fn forget_missing(&self, plugin: &str, keep: bool) -> Result<(), Refused> {
        Self::forget_missing(self, plugin, keep).map_err(Into::into)
    }

    #[inline]
    async fn refresh_blocks(&self) -> Result<(), Refused> {
        Self::refresh_blocks(self).await.map_err(Into::into)
    }

    #[inline]
    async fn adopt_waiting(&self) -> Result<Vec<String>, Refused> {
        Self::adopt_waiting(self).await.map_err(Into::into)
    }

    #[inline]
    fn settle(&self, parts: &[(&str, bool)]) -> Result<(), Refused> {
        Self::settle(self, parts).map_err(Into::into)
    }

    #[inline]
    fn need(&self, id: &str, language: Language) -> Result<Option<PluginNeed>, Refused> {
        Self::need(self, id, language).map_err(Into::into)
    }

    #[inline]
    async fn adopt(&self, programs: &[String]) -> Result<Vec<String>, Refused> {
        Self::adopt(self, programs).await.map_err(Into::into)
    }
}
