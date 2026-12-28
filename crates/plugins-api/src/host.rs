use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;

use wordperch_backup_storage_api::{Failure, Place, Storage};
use wordperch_contract::types::{PluginData, PluginDeveloper, PluginInfo};
use wordperch_core::db::Db;
use wordperch_core::language::Language;
use wordperch_music_api::Source;
use wordperch_sources_api::source::Source as FactSource;
use wordperch_speech_api::Speaker;
use wordperch_video_api::Source as VideoSource;
pub use wordperch_voice_api::{Dial, Line, Payer, Pending as VoicePending, Plugged, VoiceFormat};

use crate::folders::{Lent, Overview};
use crate::library::Library;
use crate::running::Running;

pub const KAVITA: &str = "wordperch-kavita";
pub const S3_STORAGE: &str = "s3-storage";
pub const VOICE_SERVICE: &str = "wordperch-realtime";

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct InvalidPlugin(pub String);

#[derive(Debug, thiserror::Error)]
pub enum HostError<F> {
    #[error("no such plugin")]
    NotFound,
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Package(#[from] InvalidPlugin),
    #[error(transparent)]
    Store(F),
    #[error("the plugins folder: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inspected {
    pub id: String,
    pub name: String,
    pub version: String,
    pub permissions: Vec<String>,
    pub sha256: String,
}

#[derive(Debug, Clone)]
pub struct PluginSpeaker {
    pub id: String,
    pub name: String,
    pub destination: String,
    pub data: Option<PluginData>,
    pub speaker: Arc<dyn Speaker>,
}

#[derive(Debug, Clone)]
pub struct PluginPlayer {
    pub id: String,
    pub name: String,
    pub destination: String,
    pub data: Option<PluginData>,
    pub source: Arc<dyn Source>,
}

#[derive(Debug, Clone)]
pub struct PluginVideo {
    pub id: String,
    pub name: String,
    pub source: Arc<dyn VideoSource>,
}

pub type NextChange = std::pin::Pin<Box<dyn Future<Output = Option<u64>> + Send>>;

pub trait Host<D: Db>: std::fmt::Debug + Clone + Send + Sync + Sized + 'static {
    type Running: Running;
    type Provider: wordperch_library_provider_api::LibraryProvider + Clone + std::fmt::Debug + 'static;
    fn library_provider(
        &self,
        id: &str,
        base: &str,
        ca: Option<&std::path::Path>,
    ) -> impl Future<Output = Option<Self::Provider>> + Send;
    type Services: Send + 'static;

    fn services(
        store: Arc<D::Store>,
        library: Option<Arc<dyn Library>>,
        folders: Lent,
    ) -> Result<Self::Services, String>;

    fn open(folder: PathBuf, services: Self::Services) -> Result<Self, HostError<D::Failure>>;

    fn reconcile(&self) -> impl Future<Output = Result<Vec<PluginInfo>, HostError<D::Failure>>> + Send;

    fn watch(&self);

    fn next_change(&self, seen: Option<u64>) -> NextChange;

    fn next_films(&self, seen: u64) -> NextChange;

    fn close(&self) -> impl Future<Output = ()> + Send;

    fn inspect(&self, bytes: Arc<[u8]>) -> impl Future<Output = Result<Inspected, InvalidPlugin>> + Send;

    fn developer(&self) -> Result<PluginDeveloper, HostError<D::Failure>>;

    fn set_developer(&self, on: bool) -> impl Future<Output = Result<(), HostError<D::Failure>>> + Send;

    fn list(&self) -> Result<Vec<PluginInfo>, HostError<D::Failure>>;

    fn list_in(&self, language: Language) -> Result<Vec<PluginInfo>, HostError<D::Failure>>;

    fn info(&self, id: &str) -> Result<Option<PluginInfo>, HostError<D::Failure>>;

    fn install(&self, bytes: Arc<[u8]>) -> impl Future<Output = Result<PluginInfo, HostError<D::Failure>>> + Send;

    fn approve(
        &self,
        id: &str,
        permissions: &[String],
    ) -> impl Future<Output = Result<PluginInfo, HostError<D::Failure>>> + Send;

    fn set_enabled(
        &self,
        id: &str,
        enabled: bool,
    ) -> impl Future<Output = Result<PluginInfo, HostError<D::Failure>>> + Send;

    fn configure(
        &self,
        id: &str,
        values: &[(String, String)],
    ) -> impl Future<Output = Result<PluginInfo, HostError<D::Failure>>> + Send;

    fn uninstall(&self, id: &str, keep_data: bool) -> impl Future<Output = Result<bool, HostError<D::Failure>>> + Send;

    fn folders(&self, id: &str, language: Language) -> Result<Option<Overview>, HostError<D::Failure>>;

    fn choose_folder(&self, id: &str, directory: &str) -> Result<(), HostError<D::Failure>>;

    fn remove_folder(&self, id: &str, folder: &str) -> Result<(), HostError<D::Failure>>;

    fn look_again(&self, id: &str) -> Result<(), HostError<D::Failure>>;

    fn running(&self) -> Vec<Arc<Self::Running>>;

    fn plugin(&self, id: &str) -> Option<Arc<Self::Running>>;

    fn speakers(&self) -> Vec<PluginSpeaker>;

    fn music(&self, reader: &str) -> Vec<PluginPlayer>;

    fn video(&self) -> Vec<PluginVideo>;

    fn backup_storage(&self, id: &str, place: &Place) -> Result<Arc<dyn Storage>, Failure>;

    fn looks_up(&self, id: &str) -> Vec<String>;

    fn sources(&self) -> Vec<Arc<dyn FactSource>>;

    fn voices(&self) -> Vec<Plugged>;

    fn voice_format(&self, id: &str) -> Option<VoiceFormat>;
}
