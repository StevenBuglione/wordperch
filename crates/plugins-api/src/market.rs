use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;

use wordperch_contract::types::{
    MarketplaceGet, MarketplaceItem, MarketplaceUnread, PluginChange, PluginChangeHow, PluginInfo, PluginNeed,
    PluginUpdate, PluginUpdateKind,
};
use wordperch_core::db::Db;
use wordperch_core::language::Language;

use crate::registry::Error;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShelfSource {
    pub folder: Option<PathBuf>,
    pub turned_on: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub item: MarketplaceItem,
    pub program: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Offers {
    pub offers: Vec<Offer>,
    pub unread: Vec<MarketplaceUnread>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Connector {
    pub plugin: String,
    pub program: String,
    pub name: String,
    pub icon: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetupState {
    Running,
    Stopped,
    Ready,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setup {
    pub plugin: String,
    pub program: String,
    pub asked_by: Option<String>,
    pub state: SetupState,
    pub problem: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Rejected,
    Later,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changed {
    pub kind: PluginUpdateKind,
    pub id: String,
    pub name: String,
    pub from: Option<String>,
    pub to: String,
    pub how: PluginChangeHow,
}

pub trait Market<D: Db>: std::fmt::Debug + Clone + Send + Sync + Sized + 'static {
    type Host;
    type Registries;

    fn new(store: Arc<D::Store>, host: Self::Host, registries: Self::Registries, shelf: ShelfSource) -> Self;

    fn offers(&self, language: Language) -> impl Future<Output = Result<Offers, Error<D::Failure>>> + Send;

    fn connectors(&self) -> Result<Vec<Connector>, Error<D::Failure>>;

    fn get(
        &self,
        id: &str,
        request: &MarketplaceGet,
        how: PluginChangeHow,
    ) -> impl Future<Output = Result<PluginInfo, Error<D::Failure>>> + Send;

    fn updates(&self, language: Language) -> impl Future<Output = Result<Vec<PluginUpdate>, Error<D::Failure>>> + Send;

    fn recent(&self) -> Result<Vec<PluginChange>, Error<D::Failure>>;

    fn go_back(&self, id: &str) -> impl Future<Output = Result<PluginInfo, Error<D::Failure>>> + Send;

    fn automatic(&self) -> Result<bool, Error<D::Failure>>;

    fn set_automatic(&self, on: bool) -> Result<(), Error<D::Failure>>;

    fn decision(&self, kind: PluginUpdateKind, id: &str, version: &str) -> Result<Option<Decision>, Error<D::Failure>>;

    fn decide(
        &self,
        kind: PluginUpdateKind,
        id: &str,
        version: &str,
        decision: Option<Decision>,
    ) -> Result<(), Error<D::Failure>>;

    fn note(&self, change: &Changed) -> Result<(), Error<D::Failure>>;

    fn setups(&self) -> Result<Vec<Setup>, Error<D::Failure>>;

    fn save_setup(&self, setup: &Setup) -> Result<(), Error<D::Failure>>;

    fn forget_setup(&self, plugin: &str) -> Result<(), Error<D::Failure>>;

    fn forget_missing(&self, plugin: &str, keep: bool) -> Result<(), Error<D::Failure>>;

    fn refresh_blocks(&self) -> impl Future<Output = Result<(), Error<D::Failure>>> + Send;

    fn adopt_waiting(&self) -> impl Future<Output = Result<Vec<String>, Error<D::Failure>>> + Send;

    fn settle(&self, parts: &[(&str, bool)]) -> Result<(), Error<D::Failure>>;

    fn need(&self, id: &str, language: Language) -> Result<Option<PluginNeed>, Error<D::Failure>>;

    fn adopt(&self, programs: &[String]) -> impl Future<Output = Result<Vec<String>, Error<D::Failure>>> + Send;
}
