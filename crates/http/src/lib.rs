#![recursion_limit = "256"]
use workspace_hack as _;

pub mod hosts;

pub mod api;
mod mimes;
mod notebook;
mod opds;
mod query;
mod reader;
mod release;

use std::path::PathBuf;
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};

pub use reader::require_client as require_reader_client;
pub use release::Release;
pub use wordperch_intelligence_api::settings::AiOptions;

pub use wordperch_notify_api::automations::Options as AutomationOptions;
pub use wordperch_notify_api::sender::Options as PushOptions;

#[derive(Debug)]
pub struct FrontDoor {
    pub base: String,
    pub web: PathBuf,
    pub release: Release,
    pub api: api::ApiConfig,
    pub startup: api::Startup,
}

pub fn router<S: Services>(front: FrontDoor) -> Router {
    serving::<S>(front).0
}

#[derive(Debug)]
pub struct Closer<S: Services>(Arc<api::Api<S>>);

impl<S: Services> Closer<S> {
    pub async fn close(self) {
        tokio::join!(self.0.close_openings(), self.0.close_plugins(), self.0.close_agents());
        self.0.close_records().await;
    }
}

pub fn serving<S: Services>(front: FrontDoor) -> (Router, Closer<S>) {
    let api = Arc::new(api::Api::new(front.api, front.base.clone(), front.startup));
    api.start();
    let state = Arc::new(Shared {
        reader: reader::Reader::new(front.web),
        api,
        base: front.base,
        release: front.release,
    });
    let closer = Closer(Arc::clone(&state.api));
    (Router::new().fallback(serve::<S>).with_state(state), closer)
}

#[derive(Debug)]
struct Shared<S: Services> {
    base: String,
    release: Release,
    reader: reader::Reader,
    api: Arc<api::Api<S>>,
}

async fn serve<S: Services>(State(state): State<Arc<Shared<S>>>, request: Request) -> Response {
    api::watched(&state.api, request, |request| answer(&state, request)).await
}

async fn answer<S: Services>(state: &Shared<S>, request: Request) -> Response {
    let api = &state.api;
    let request = api.respell(request);
    let request = match fixed(state, request).await {
        Ok(response) => return response,
        Err(request) => *request,
    };
    let request = if api.owns(&request) {
        match api.serve(request).await {
            Ok(response) => return response,
            Err(request) => request,
        }
    } else {
        request
    };
    Box::pin(api.fallback(request)).await
}

async fn fixed<S: Services>(state: &Shared<S>, request: Request) -> Result<Response, Box<Request>> {
    if request.method() != Method::GET || !fixed_path(&state.base, request.uri().path()) {
        return Err(Box::new(request));
    }
    let request = match state.api.refuse_key(request).await {
        Ok(request) => request,
        Err(refusal) => return Ok(refusal),
    };
    if query::Query::of(request.uri()).is_err() {
        return Ok(query::refused());
    }
    let asked = api::support::language_in(request.headers());
    let path = request.uri().path();
    if path == "/health/live" {
        return Ok(json(StatusCode::OK, r#"{"status":"ok"}"#.to_owned()));
    }
    let Some(local) = path.strip_prefix(state.base.as_str()) else {
        return Err(Box::new(request));
    };
    if local == "/api/v2/release" {
        let mut response = json(StatusCode::OK, state.release.json());
        response
            .headers_mut()
            .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
        return Ok(response);
    }
    if local == "/release-notes" {
        return Ok(state.release.notes_response(asked));
    }
    let file = local.strip_prefix("/reader/").map(str::to_owned);
    if let Some(file) = file
        && let Some(response) = state.reader.serve(&file, request.headers()).await
    {
        return Ok(response);
    }
    Err(Box::new(request))
}

fn fixed_path(base: &str, path: &str) -> bool {
    path == "/health/live"
        || path.strip_prefix(base).is_some_and(|local| {
            local == "/api/v2/release" || local == "/release-notes" || local.starts_with("/reader/")
        })
}

fn json(status: StatusCode, body: String) -> Response {
    let mut response = (status, Body::from(body)).into_response();
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
    response
}

pub trait Services: std::fmt::Debug + Clone + Copy + Default + Send + Sync + 'static {
    type Jobs: wordperch_jobs_api::Queue<wordperch_store::Sqlite>
        + wordperch_jobs_api::Backup<wordperch_store::Sqlite>
        + wordperch_jobs_api::alerts::Alerts<wordperch_store::Sqlite>
        + Send
        + Sync
        + 'static;
    type Address: wordperch_address_api::Addresses;
    type Updates: wordperch_updates_api::Updates;
    type Telemetry: wordperch_telemetry_api::Settings<wordperch_store::Sqlite>;
    type TelemetryRecords: wordperch_telemetry_api::Records;
    type BackupStorage: wordperch_backup_storage_api::Choices<wordperch_store::Sqlite>
        + wordperch_backup_storage_api::Copier
        + Send
        + Sync
        + 'static;
    type Study: wordperch_study_api::Common<wordperch_store::Sqlite>;
    type StudyBundle: wordperch_study_api::bundle::Bundle<wordperch_store::Sqlite>;
    type StudyEnrichments: wordperch_study_api::enrichments::Enrichments<wordperch_store::Sqlite>;
    type StudyGrants: wordperch_study_api::grants::Grants<wordperch_store::Sqlite>;
    type StudyJobs: wordperch_study_api::jobs::Jobs<wordperch_store::Sqlite>;
    type StudyMetadata: wordperch_study_api::metadata::Metadata<wordperch_store::Sqlite>;
    type StudyNotes: wordperch_study_api::notes::Notes<wordperch_store::Sqlite>;
    type StudySearch: wordperch_study_api::search::Search<wordperch_store::Sqlite>;
    type StudyReading: wordperch_study_api::reading::Reading<wordperch_store::Sqlite>;
    type Accounts: wordperch_accounts_api::Common<wordperch_store::Sqlite>;
    type AccountsAdminTrust: wordperch_accounts_api::admin_trust::AdminTrust<wordperch_store::Sqlite>;
    type AccountsDevices: wordperch_accounts_api::devices::Devices<wordperch_store::Sqlite>;
    type AccountsDisplay: wordperch_accounts_api::display::Display<wordperch_store::Sqlite>;
    type AccountsHousehold: wordperch_accounts_api::household::Household<wordperch_store::Sqlite>;
    type AccountsIdentity: wordperch_accounts_api::identity::Identity<wordperch_store::Sqlite>;
    type AccountPasskeys: wordperch_accounts_api::passkeys::Passkeys<wordperch_store::Sqlite>;
    type AccountsLocal: wordperch_accounts_api::local::Local<wordperch_store::Sqlite>;
    type AccountsKavita: wordperch_accounts_api::kavita::Kavita<wordperch_store::Sqlite>;
    type AccountsKeys: wordperch_accounts_api::keys::Keys<wordperch_store::Sqlite>;
    type AccountsOidcSignIn: wordperch_accounts_api::oidc_sign_in::OidcSignIn<wordperch_store::Sqlite>;
    type AccountsOutside: wordperch_accounts_api::outside::OutsideIdentity<wordperch_store::Sqlite>;
    type AccountsOwner: wordperch_accounts_api::owner::Owner<wordperch_store::Sqlite>;
    type AccountsOwnerReaders: wordperch_accounts_api::owner_readers::OwnerReaders<wordperch_store::Sqlite>;
    type Permissions: wordperch_permissions_api::Permissions + Send + Sync + 'static;
    type AccountsPermissions: wordperch_accounts_api::permissions::Permissions<wordperch_store::Sqlite>;
    type AccountsProviderSessions: wordperch_accounts_api::provider_sessions::ProviderSessions<wordperch_store::Sqlite>;
    type AccountsReader: wordperch_accounts_api::reader::Reader<wordperch_store::Sqlite>;
    type AccountsReadingApps: wordperch_accounts_api::reading_apps::ReadingApps<wordperch_store::Sqlite>;
    type AccountsStanding: wordperch_accounts_api::standing::Standing<wordperch_store::Sqlite> + Send + Sync + 'static;
    type AccountsUpstream: wordperch_accounts_api::upstream::Upstream<wordperch_store::Sqlite>;
    type AccountsVault: wordperch_accounts_api::vault::Vault<wordperch_store::Sqlite>;
    type AccountsOidc: wordperch_accounts_api::oidc::OidcClient;
    type LibraryBookmarks: wordperch_library_api::bookmarks::Bookmarks<wordperch_store::Sqlite>;
    type LibraryCatalog: wordperch_library_api::catalog::Catalog<wordperch_store::Sqlite>;
    type LibraryCatalogQuery: wordperch_library_api::catalog::query::QueryCalls<wordperch_store::Sqlite>;
    type LibraryCatalogSearch: wordperch_library_api::catalog::search::Search<wordperch_store::Sqlite>;
    type LibraryCatalogStates: wordperch_library_api::catalog::states::States<wordperch_store::Sqlite>;
    type LibraryCatalogSync: wordperch_library_api::catalog::sync::Sync<wordperch_store::Sqlite>;
    type LibraryCoverChecks: wordperch_library_api::cover_checks::CoverChecks<wordperch_store::Sqlite>;
    type LibraryOwnCovers: wordperch_library_api::own_covers::OwnCovers<wordperch_store::Sqlite>;
    type LibraryOwnDetails: wordperch_library_api::own_details::OwnDetails<wordperch_store::Sqlite>;
    type LibraryFirstPublished: wordperch_library_api::first_published::FirstPublished<wordperch_store::Sqlite>;
    type LibraryRecordings: wordperch_library_api::recordings::Recordings<wordperch_store::Sqlite>;
    type LibraryFitting: wordperch_library_api::fitting::Fitting;
    type LibraryPlacing: wordperch_library_api::fitting::Placing<wordperch_store::Sqlite>;
    type LibraryTidy: wordperch_library_api::tidy::Tidy<wordperch_store::Sqlite>;
    type LibraryShowcase: wordperch_library_api::showcase::Covers;
    type LibraryPeople: wordperch_library_api::people::People<wordperch_store::Sqlite>;
    type LibraryPortraits: wordperch_library_api::people::PortraitFiles;
    type Sources: wordperch_sources_api::Sources<wordperch_store::Sqlite>;
    type SourceBooks: wordperch_sources_api::books::Books<wordperch_store::Sqlite>;
    type LibraryCatalogText: wordperch_library_api::catalog::text::Text<wordperch_store::Sqlite>;
    type LibraryCopies: wordperch_library_api::copies::Copies<wordperch_store::Sqlite>;
    type LibraryEvents: wordperch_library_api::events::Events<wordperch_store::Sqlite>;
    type LibraryFonts: wordperch_library_api::fonts::FontsCalls<wordperch_store::Sqlite>;
    type LibraryHighlights: wordperch_library_api::highlights::Highlights<wordperch_store::Sqlite>;
    type LibraryHomeAdmin: wordperch_library_api::home::admin::Admin<wordperch_store::Sqlite>;
    type LibraryHomeBooks: wordperch_library_api::home::books::Books<wordperch_store::Sqlite>;
    type LibraryHomeCinema: wordperch_library_api::home::cinema::Cinema<wordperch_store::Sqlite>;
    type LibraryHomeEditions: wordperch_library_api::home::editions::Editions<wordperch_store::Sqlite>;
    type LibraryHomeShelves: wordperch_library_api::home::shelves::Shelves<wordperch_store::Sqlite>;
    type LibraryInbox: wordperch_library_api::inbox::Inbox<wordperch_store::Sqlite>;
    type LibraryLoans: wordperch_library_api::loans::Loans<wordperch_store::Sqlite>;
    type Adding: wordperch_folders_api::adding::Adding<wordperch_store::Sqlite>;
    type Folders: wordperch_folders_api::Folders<wordperch_store::Sqlite>;
    type LibraryMembers: wordperch_library_api::members::Members<wordperch_store::Sqlite>;
    type LibraryNotebook: wordperch_library_api::notebook::Notebook<wordperch_store::Sqlite>;
    type LibraryNotes: wordperch_library_api::notes::Notes<wordperch_store::Sqlite>;
    type LibraryOffline: wordperch_library_api::offline::Offline<wordperch_store::Sqlite>;
    type LibraryShelves: wordperch_library_api::shelves::Shelves<wordperch_store::Sqlite>;
    type LibrarySource: wordperch_library_api::source::SourceCalls<wordperch_store::Sqlite>;
    type LibrarySuggestions: wordperch_library_api::suggestions::Suggestions<wordperch_store::Sqlite>;
    type LibraryWorks: wordperch_library_api::works::Works<wordperch_store::Sqlite>;
    type ReadingAccount: wordperch_reading_api::account::Account<wordperch_store::Sqlite>;
    type ReadingDisplay: wordperch_reading_api::display::Display<wordperch_store::Sqlite>;
    type ReadingEdition: wordperch_reading_api::edition::Edition<wordperch_store::Sqlite>;
    type ReadingEvidence: wordperch_reading_api::evidence::Evidence<wordperch_store::Sqlite>;
    type ReadingExport: wordperch_reading_api::export::Export<wordperch_store::Sqlite>;
    type ReadingFeedback: wordperch_reading_api::feedback::Feedback<wordperch_store::Sqlite>;
    type ReadingForget: wordperch_reading_api::forget::Forget<wordperch_store::Sqlite>;
    type ReadingInbox: wordperch_reading_api::inbox::InboxCalls<wordperch_store::Sqlite>;
    type ReadingMusic: wordperch_reading_api::music::BookMusic<wordperch_store::Sqlite>;
    type ReadingMarks: wordperch_reading_api::marks::MarksCalls<wordperch_store::Sqlite>;
    type ReadingPosition: wordperch_reading_api::position::Position<wordperch_store::Sqlite>;
    type ReadingPrepared: wordperch_reading_api::prepared::Prepared<wordperch_store::Sqlite>;
    type ReadingPrinted: wordperch_reading_api::printed::Printed<wordperch_store::Sqlite>;
    type ReadingRemote: wordperch_reading_api::remote::Remote<wordperch_store::Sqlite>;
    type ReadingRestore: wordperch_reading_api::restore::Restore<wordperch_store::Sqlite>;
    type ReadingShared: wordperch_reading_api::shared::Shared<wordperch_store::Sqlite>;
    type ReadingStats: wordperch_reading_api::stats::StatsCalls<wordperch_store::Sqlite>;
    type NotifyAutomations: wordperch_notify_api::automations::Automations<wordperch_store::Sqlite>;
    type NotifyHooks: wordperch_notify_api::hooks::HooksCalls<wordperch_store::Sqlite>;
    type NotifyPush: wordperch_notify_api::push::Push<wordperch_store::Sqlite>;
    type NotifySender: wordperch_notify_api::sender::Sender<wordperch_store::Sqlite>;
    type NotifyTargets: wordperch_notify_api::targets::Targets<wordperch_store::Sqlite>;
    type NotifyVapid: wordperch_notify_api::vapid::Vapid<wordperch_store::Sqlite>;
    type FolderProvider: std::fmt::Debug + wordperch_folders_api::NativeProvider<wordperch_store::Sqlite>;
    type KavitaClient: wordperch_kavita_api::client::Client
        + wordperch_kavita_api::client::Adapt<
            Self::FolderProvider,
            <Self::PluginHost as wordperch_plugins_api::host::Host<wordperch_store::Sqlite>>::Provider,
        >;
    type McpJson: wordperch_mcp_api::json::JsonCalls<wordperch_store::Sqlite>;
    type McpRpc: wordperch_mcp_api::rpc::Rpc<wordperch_store::Sqlite>;
    type McpTokens: wordperch_mcp_api::tokens::Tokens<wordperch_store::Sqlite>;
    type McpTools: wordperch_mcp_api::tools::Tools<wordperch_store::Sqlite>;
    type PluginHost: wordperch_plugins_api::host::Host<wordperch_store::Sqlite> + wordperch_notify_api::hooks::Hooks;
    type PluginRegistries: wordperch_plugins_api::registry::Registries<wordperch_store::Sqlite, Host = Self::PluginHost>;
    type PluginMarket: wordperch_plugins_api::market::Market<
            wordperch_store::Sqlite,
            Host = Self::PluginHost,
            Registries = Self::PluginRegistries,
        >;
    type Music: wordperch_music_api::Access<wordperch_store::Sqlite>
        + wordperch_music_api::Places<wordperch_store::Sqlite>;
    type Creations: wordperch_creations_api::Creations + std::fmt::Debug;
    type Helpers: wordperch_helpers_api::Helpers<wordperch_store::Sqlite> + std::fmt::Debug;
    type Audiobooks: wordperch_audiobooks_api::Audiobooks<wordperch_store::Sqlite>;
    type FolderAudio: wordperch_folders_api::audio::Audio<wordperch_store::Sqlite>;
    type Video: wordperch_video_api::Access<wordperch_store::Sqlite>
        + wordperch_video_api::Index<wordperch_store::Sqlite>
        + wordperch_video_api::Links<wordperch_store::Sqlite>
        + wordperch_video_api::Trailers<wordperch_store::Sqlite>
        + wordperch_video_api::Films<wordperch_store::Sqlite>
        + wordperch_video_api::Watching<wordperch_store::Sqlite>;
    type Notebook: wordperch_notebook_api::Notebook<wordperch_store::Sqlite>;
    type SpeechChoices: wordperch_speech_api::Choices<wordperch_store::Sqlite>;
    type SpeechReceipts: wordperch_speech_api::Receipts<wordperch_store::Sqlite>;
    type SpeechConnect: wordperch_speech_api::Connect;
    type VoiceChoices: wordperch_voice_api::Choices<wordperch_store::Sqlite>;
    type VoiceConnect: wordperch_voice_api::Connect;
    type Ai: wordperch_intelligence_api::Hosts<wordperch_store::Sqlite>;
    type AiProviders: wordperch_providers_api::Hosts<wordperch_store::Sqlite>;
    type AiAgentTokens: wordperch_intelligence_api::agent_tokens::AgentTokensCalls<wordperch_store::Sqlite, Self::Ai>;
    type AiAsking: wordperch_intelligence_api::assistant::asking::AskingCalls<wordperch_store::Sqlite, Self::Ai>;
    type AiHistory: wordperch_intelligence_api::assistant::history::HistoryCalls<wordperch_store::Sqlite, Self::Ai>;
    type AiModels: wordperch_intelligence_api::assistant::models::ModelsCalls<wordperch_store::Sqlite, Self::Ai, Self::AiProviders>;
    type AiOffer: wordperch_intelligence_api::assistant::offer::OfferCalls<wordperch_store::Sqlite, Self::Ai>;
    type AiReturning: wordperch_intelligence_api::returning::ReturningCalls<wordperch_store::Sqlite, Self::Ai>;
    type AiScope: wordperch_intelligence_api::assistant::scope::ScopeCalls<wordperch_store::Sqlite, Self::Ai>;
    type AiTurns: wordperch_intelligence_api::assistant::turns::TurnsCalls<wordperch_store::Sqlite, Self::Ai>;
    type AiConsents: wordperch_intelligence_api::consents::ConsentsCalls<wordperch_store::Sqlite, Self::Ai>;
    type AiLedger: wordperch_intelligence_api::gate::ledger::LedgerCalls<wordperch_store::Sqlite, Self::Ai>;
    type AiPreferences: wordperch_intelligence_api::preferences::PreferencesCalls<wordperch_store::Sqlite, Self::Ai>;
    type AiProjects: wordperch_intelligence_api::projects::ProjectsCalls<wordperch_store::Sqlite, Self::Ai>;
    type AiSettings: wordperch_intelligence_api::settings::SettingsCalls<wordperch_store::Sqlite, Self::Ai>;
    type AiSpaces: wordperch_intelligence_api::spaces::SpacesCalls<wordperch_store::Sqlite, Self::Ai>;
    type AiStudyModel: wordperch_intelligence_api::study::model::ModelCalls<wordperch_store::Sqlite, Self::Ai>;
    type AiStudySettings: wordperch_intelligence_api::study::settings::SettingsCalls<wordperch_store::Sqlite, Self::Ai>;
    type AiStudyStore: wordperch_intelligence_api::study::store::StoreCalls<wordperch_store::Sqlite, Self::Ai>;
    type AiTaskStore: wordperch_intelligence_api::tasks::store::StoreCalls<wordperch_store::Sqlite, Self::Ai>;
    type AiThreads: wordperch_intelligence_api::threads::ThreadsCalls<wordperch_store::Sqlite, Self::Ai>;
    type AiUsage: wordperch_intelligence_api::usage::UsageCalls<wordperch_store::Sqlite, Self::Ai>;
    type AiVoice: wordperch_intelligence_api::voice::VoiceCalls<wordperch_store::Sqlite, Self::Ai>;
    type AiVoiceSession: wordperch_intelligence_api::voice::session::SessionCalls<wordperch_store::Sqlite, Self::Ai>;
    fn ai_accounts(
        store: Arc<wordperch_store::Store>,
        aead: Arc<dyn Fn() -> Option<Arc<wordperch_crypto::tink::Aead>> + Send + Sync>,
        host: Option<&Arc<wordperch_agents::host::AgentHost>>,
        harnesses: Arc<dyn wordperch_harness_api::Harnesses>,
        setup: wordperch_providers_api::accounts::Setup<'_, hosts::Accounts<Self>>,
    ) -> hosts::Accounts<Self>;
    fn openrouter_models() -> hosts::OpenRouterList<Self>;
    fn harnesses(plugins: Option<Self::PluginHost>) -> Arc<dyn wordperch_harness_api::Harnesses>;
    fn agent_plans(harnesses: Arc<dyn wordperch_harness_api::Harnesses>) -> wordperch_agents::host::PlanSource;
    fn supplied_programs(
        harnesses: Arc<dyn wordperch_harness_api::Harnesses>,
    ) -> wordperch_agents::recipes::supplied::SuppliedFn;
}

#[derive(Debug)]
pub struct Ports<S>(std::marker::PhantomData<fn() -> S>);

impl<S: Services> wordperch_intelligence_api::config::Config<wordperch_store::Sqlite> for Ports<S> {
    type Permissions = S::AccountsPermissions;
    type Bookmarks = S::LibraryBookmarks;
    type Catalog = S::LibraryCatalog;
    type Notes = S::LibraryNotes;
    type Loans = S::LibraryLoans;
    type Events = S::LibraryEvents;
    type Account = S::ReadingAccount;
    type Evidence = S::ReadingEvidence;
    type Position = S::ReadingPosition;
    type Printed = S::ReadingPrinted;
}

#[cfg(test)]
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Tested;

#[cfg(test)]
impl Services for Tested {
    type Jobs = wordperch_jobs::Jobs;
    type Address = wordperch_address::Address;
    type Updates = wordperch_updates::Updates;
    type Telemetry = wordperch_telemetry::Telemetry;
    type TelemetryRecords = wordperch_telemetry::Kept;
    type BackupStorage = wordperch_backup_storage::BackupStorage;
    type Study = wordperch_study::Study;
    type StudyBundle = wordperch_study::Study;
    type StudyEnrichments = wordperch_study::Study;
    type StudyGrants = wordperch_study::Study;
    type StudyJobs = wordperch_study::Study;
    type StudyMetadata = wordperch_study::Study;
    type StudyNotes = wordperch_study::Study;
    type StudySearch = wordperch_study::Study;
    type StudyReading = wordperch_reading::Reading<wordperch_library::Library>;
    type Accounts = wordperch_accounts::Accounts;
    type AccountsAdminTrust = wordperch_accounts::Accounts;
    type AccountsDevices = wordperch_accounts::Accounts;
    type AccountsDisplay = wordperch_accounts::Accounts;
    type AccountsHousehold = wordperch_accounts::Accounts;
    type AccountsIdentity = wordperch_accounts::Accounts;
    type AccountPasskeys = wordperch_accounts::passkeys::Authenticator;
    type AccountsLocal = wordperch_accounts::Accounts;
    type AccountsKavita = wordperch_accounts::Accounts;
    type AccountsKeys = wordperch_accounts::Accounts;
    type AccountsOidcSignIn = wordperch_accounts::Accounts;
    type AccountsOutside = wordperch_accounts::Accounts;
    type AccountsOwner = wordperch_accounts::Accounts;
    type AccountsOwnerReaders = wordperch_accounts::Accounts;
    type Permissions = wordperch_permissions::Permissions;
    type AccountsPermissions = wordperch_accounts::Accounts;
    type AccountsProviderSessions = wordperch_accounts::Accounts;
    type AccountsReader = wordperch_accounts::Accounts;
    type AccountsReadingApps = wordperch_accounts::Accounts;
    type AccountsStanding = wordperch_accounts::Accounts;
    type AccountsUpstream = wordperch_accounts::Accounts;
    type AccountsVault = wordperch_accounts::Accounts;
    type AccountsOidc = wordperch_accounts::oidc::Client;
    type LibraryBookmarks = wordperch_library::Library;
    type LibraryCatalog = wordperch_library::Library;
    type LibraryCatalogQuery = wordperch_library::Library;
    type LibraryCatalogSearch = wordperch_library::Library;
    type LibraryCatalogStates = wordperch_library::Library;
    type LibraryCatalogSync = wordperch_library::Library;
    type LibraryCoverChecks = wordperch_library::Library;
    type LibraryOwnCovers = wordperch_library::Library;
    type LibraryOwnDetails = wordperch_library::Library;
    type LibraryFirstPublished = wordperch_library::Library;
    type LibraryRecordings = wordperch_library::Library;
    type LibraryFitting = wordperch_library::Library;
    type LibraryPlacing = wordperch_library::Library;
    type LibraryTidy = wordperch_library::Library;
    type LibraryShowcase = wordperch_library::showcase::Showcase;
    type LibraryPeople = wordperch_library::Library;
    type LibraryPortraits = wordperch_library::people::Portraits;
    type Sources = wordperch_sources::Sources;
    type SourceBooks = wordperch_sources::Sources;
    type LibraryCatalogText = wordperch_library::Library;
    type LibraryCopies = wordperch_library::Library;
    type LibraryEvents = wordperch_library::Library;
    type LibraryFonts = wordperch_library::Library;
    type LibraryHighlights = wordperch_library::Library;
    type LibraryHomeAdmin = wordperch_library::Library;
    type LibraryHomeBooks = wordperch_library::Library;
    type LibraryHomeCinema = wordperch_library::Library;
    type LibraryHomeEditions = wordperch_library::Library;
    type LibraryHomeShelves = wordperch_library::Library;
    type LibraryInbox = wordperch_library::Library;
    type LibraryLoans = wordperch_library::Library;
    type Adding = wordperch_folders::Folders;
    type Folders = wordperch_folders::Folders;
    type LibraryMembers = wordperch_library::Library;
    type LibraryNotebook = wordperch_library::Library;
    type LibraryNotes = wordperch_library::Library;
    type LibraryOffline = wordperch_library::Library;
    type LibraryShelves = wordperch_library::Library;
    type LibrarySource = wordperch_library::Library;
    type LibrarySuggestions = wordperch_library::Library;
    type LibraryWorks = wordperch_library::Library;
    type ReadingAccount = wordperch_reading::Reading<wordperch_library::Library>;
    type ReadingDisplay = wordperch_reading::Reading<wordperch_library::Library>;
    type ReadingEdition = wordperch_reading::Reading<wordperch_library::Library>;
    type ReadingEvidence = wordperch_reading::Reading<wordperch_library::Library>;
    type ReadingExport = wordperch_reading::Reading<wordperch_library::Library>;
    type ReadingFeedback = wordperch_reading::Reading<wordperch_library::Library>;
    type ReadingForget = wordperch_reading::Reading<wordperch_library::Library>;
    type ReadingInbox = wordperch_reading::Reading<wordperch_library::Library>;
    type ReadingMusic = wordperch_reading::Reading<wordperch_library::Library>;
    type ReadingMarks = wordperch_reading::Reading<wordperch_library::Library>;
    type ReadingPosition = wordperch_reading::Reading<wordperch_library::Library>;
    type ReadingPrepared = wordperch_reading::Reading<wordperch_library::Library>;
    type ReadingPrinted = wordperch_reading::Reading<wordperch_library::Library>;
    type ReadingRemote = wordperch_reading::Reading<wordperch_library::Library>;
    type ReadingRestore = wordperch_reading::Reading<wordperch_library::Library>;
    type ReadingShared = wordperch_reading::Reading<wordperch_library::Library>;
    type ReadingStats = wordperch_reading::Reading<wordperch_library::Library>;
    type NotifyAutomations = wordperch_notify::Notify;
    type NotifyHooks = wordperch_notify::Notify;
    type NotifyPush = wordperch_notify::Notify;
    type NotifySender = wordperch_notify::Notify;
    type NotifyTargets = wordperch_notify::Notify;
    type NotifyVapid = wordperch_notify::Notify;
    type FolderProvider = wordperch_folders::Provider;
    type KavitaClient = wordperch_kavita::LibraryClient<
        wordperch_kavita::bridge::Pair<Self::FolderProvider, wordperch_plugins::library_provider::WasmLibraryProvider>,
    >;
    type McpJson = wordperch_mcp::Mcp;
    type McpRpc = wordperch_mcp::Mcp;
    type McpTokens = wordperch_mcp::Mcp;
    type McpTools = wordperch_mcp::Mcp;
    type PluginHost = wordperch_plugins::Host;
    type PluginRegistries = wordperch_plugins::registry::Registries;
    type PluginMarket = wordperch_plugins::market::Market;
    type Music = wordperch_music::Music;
    type Creations = wordperch_creations::Creations;
    type Helpers = wordperch_helpers::Helpers<Self::Creations>;
    type Audiobooks = wordperch_audiobooks::Audiobooks;
    type FolderAudio = wordperch_folders::Folders;
    type Video = wordperch_video::Video;
    type Notebook = wordperch_notebook::Notebook;
    type SpeechChoices = wordperch_speech::Speech;
    type SpeechReceipts = wordperch_speech::Speech;
    type SpeechConnect = wordperch_speech::Speech;
    type VoiceChoices = wordperch_intelligence::Intelligence;
    type VoiceConnect = wordperch_providers::Providers;
    type Ai = wordperch_intelligence::Intelligence;
    type AiProviders = wordperch_providers::Providers;
    type AiAgentTokens = wordperch_intelligence::Intelligence;
    type AiAsking = wordperch_intelligence::Intelligence;
    type AiHistory = wordperch_intelligence::Intelligence;
    type AiModels = wordperch_intelligence::Intelligence;
    type AiOffer = wordperch_intelligence::Intelligence;
    type AiReturning = wordperch_intelligence::Intelligence;
    type AiScope = wordperch_intelligence::Intelligence;
    type AiTurns = wordperch_intelligence::Intelligence;
    type AiConsents = wordperch_intelligence::Intelligence;
    type AiLedger = wordperch_intelligence::Intelligence;
    type AiPreferences = wordperch_intelligence::Intelligence;
    type AiProjects = wordperch_intelligence::Intelligence;
    type AiSettings = wordperch_intelligence::Intelligence;
    type AiSpaces = wordperch_intelligence::Intelligence;
    type AiStudyModel = wordperch_intelligence::Intelligence;
    type AiStudySettings = wordperch_intelligence::Intelligence;
    type AiStudyStore = wordperch_intelligence::Intelligence;
    type AiTaskStore = wordperch_intelligence::Intelligence;
    type AiThreads = wordperch_intelligence::Intelligence;
    type AiUsage = wordperch_intelligence::Intelligence;
    type AiVoice = wordperch_intelligence::Intelligence;
    type AiVoiceSession = wordperch_intelligence::Intelligence;

    fn ai_accounts(
        store: Arc<wordperch_store::Store>,
        aead: Arc<dyn Fn() -> Option<Arc<wordperch_crypto::tink::Aead>> + Send + Sync>,
        host: Option<&Arc<wordperch_agents::host::AgentHost>>,
        harnesses: Arc<dyn wordperch_harness_api::Harnesses>,
        setup: wordperch_providers_api::accounts::Setup<'_, wordperch_providers::accounts::Accounts>,
    ) -> wordperch_providers::accounts::Accounts {
        wordperch_providers::wiring::accounts::<<Self as Services>::AccountsVault, <Self as Services>::Ai>(
            store, aead, host, harnesses, setup,
        )
    }

    fn openrouter_models() -> wordperch_intelligence::catalog::OpenRouterList {
        wordperch_intelligence::catalog::OpenRouterList::new(wordperch_providers::wiring::openrouter_models())
    }

    fn harnesses(plugins: Option<Self::PluginHost>) -> Arc<dyn wordperch_harness_api::Harnesses> {
        Arc::new(wordperch_plugins::harness::Installed::new(plugins))
    }

    fn agent_plans(harnesses: Arc<dyn wordperch_harness_api::Harnesses>) -> wordperch_agents::host::PlanSource {
        wordperch_providers::plans::source(harnesses)
    }

    fn supplied_programs(
        harnesses: Arc<dyn wordperch_harness_api::Harnesses>,
    ) -> wordperch_agents::recipes::supplied::SuppliedFn {
        wordperch_providers::plugged::supplied(harnesses)
    }
}
