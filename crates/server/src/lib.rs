use workspace_hack as _;

#[derive(Debug, Clone, Copy, Default)]
pub struct Wired;

pub type Domains = wordperch_http::Ports<Wired>;

impl wordperch_http::Services for Wired {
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
    type Audiobooks = wordperch_audiobooks::Audiobooks;
    type FolderAudio = wordperch_folders::Folders;
    type Music = wordperch_music::Music;
    type Creations = wordperch_creations::Creations;
    type Helpers = wordperch_helpers::Helpers<Self::Creations>;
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
        store: std::sync::Arc<wordperch_store::Store>,
        aead: std::sync::Arc<dyn Fn() -> Option<std::sync::Arc<wordperch_crypto::tink::Aead>> + Send + Sync>,
        host: Option<&std::sync::Arc<wordperch_agents::host::AgentHost>>,
        harnesses: std::sync::Arc<dyn wordperch_harness_api::Harnesses>,
        setup: wordperch_providers_api::accounts::Setup<'_, wordperch_providers::accounts::Accounts>,
    ) -> wordperch_providers::accounts::Accounts {
        wordperch_providers::wiring::accounts::<
            <Self as wordperch_http::Services>::AccountsVault,
            <Self as wordperch_http::Services>::Ai,
        >(store, aead, host, harnesses, setup)
    }

    fn openrouter_models() -> wordperch_intelligence::catalog::OpenRouterList {
        wordperch_intelligence::catalog::OpenRouterList::new(wordperch_providers::wiring::openrouter_models())
    }

    fn harnesses(plugins: Option<Self::PluginHost>) -> std::sync::Arc<dyn wordperch_harness_api::Harnesses> {
        std::sync::Arc::new(wordperch_plugins::harness::Installed::new(plugins))
    }

    fn agent_plans(
        harnesses: std::sync::Arc<dyn wordperch_harness_api::Harnesses>,
    ) -> wordperch_agents::host::PlanSource {
        wordperch_providers::plans::source(harnesses)
    }

    fn supplied_programs(
        harnesses: std::sync::Arc<dyn wordperch_harness_api::Harnesses>,
    ) -> wordperch_agents::recipes::supplied::SuppliedFn {
        wordperch_providers::plugged::supplied(harnesses)
    }
}
