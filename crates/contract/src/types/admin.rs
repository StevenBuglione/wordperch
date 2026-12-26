mod access;
mod address;
mod agents;
mod copies;
mod home;
mod libraries;
mod marketplace;
mod plugins;
mod readers;
mod server;
mod updates;
mod upkeep;

pub use access::{
    AdminAccess, AdminAccountCreated, AdminAccountRequest, AdminApproval, AdminApprovalFinish, AdminApprovalRequest,
    AdminApprovalRequests, AdminApprovalStatus, AdminDecision, AdminDecisionChoice, AdminDeviceSecret,
    AdminOpenRequest, AdminTrustRequest, TrustedAdminDevice, TrustedAdminDevices,
};
pub use address::{AddressChoice, AddressPhase, AddressReach, ServerAddress};
pub use agents::{
    AdminAiTasks, AgentDownloadApproval, AgentImage, AgentRecipe, AgentRecipeOrigin, AgentRecipeProblem,
    AgentRecipeRegistry, AgentRecipeRegistryInput, AgentRecipes, AgentRun, AgentRunKind, AgentRunOutcome,
    AgentRuntimeStatus, AgentRuntimeStatusUpdates, ContainerEngine, ContainerEngineKind, EgressRefusalView, EgressView,
    EgressViewState, HarnessCheck, HarnessCheckOutcome, HarnessInstall, HarnessInstallPhase, HarnessReadiness,
    HarnessReadinessState, LocalProviderGrant, LocalProviderGrantUpdate, ModelOption, ProviderId, UsageSpend,
    UsageSummary, UsageSummaryCostsItem, UsageSummaryLimits,
};
pub use copies::{
    BackupCopies, BackupCopy, BackupCopyRestore, BackupCopySearch, BackupStorage, BackupStorageChange,
    BackupStorageSaved, CopyFetch, CopyProblem, CopyProgress, RecoveryKeyConfirmation, SentCopy,
};
pub use home::{
    AdminHome, AdminHomeChange, AdminHomeDate, AdminHomeDateInput, AdminHomeEdition, AdminHomeEditionSource,
    AdminHomeRow, AdminHomeTheme,
};
pub use libraries::{
    AdminLibraries, AdminLibrary, AdminLibraryState, AdminMetadataJob, AdminMetadataJobs, LibraryChange,
    LibraryConfiguration, LibraryConfigured, LibraryKind, LibraryOrder, MatchBook, NewLibrary, SourceReplacementInput,
    SourceReplacementPreview, SourceReplacementPreviewArchived, SourceReplacementResult, WorkMatches,
    WorkMatchesDecisionsItem, WorkMatchesDecisionsItemDecision, WorkMatchesLinksItem, WorkMatchesLinksItemLink,
    WorkMatchesSuggestionsItem, WorkMatchesSuggestionsItemReason, WorkPair, WorkSplit,
};
pub use marketplace::{
    Marketplace, MarketplaceCategory, MarketplaceGet, MarketplaceItem, MarketplaceProgram, MarketplaceProgress,
    MarketplaceRelease, MarketplaceState, MarketplaceStep, MarketplaceStepName, MarketplaceStepState,
    MarketplaceUnread, PluginChange, PluginChangeHow, PluginNeed, PluginUpdate, PluginUpdateFailure, PluginUpdateKind,
    PluginUpdateLater, PluginUpdates, PluginUpdatesChange, PluginUpdatesStarted,
};
pub use plugins::{
    PluginChannel, PluginContract, PluginData, PluginDeclaration, PluginDeveloper, PluginDeveloperChange, PluginFolder,
    PluginFolderChoice, PluginFolders, PluginInfo, PluginList, PluginPayer, PluginProblem, PluginProgram,
    PluginPullAccess, PluginRegistry, PluginRegistryEntry, PluginRegistryEntryAction, PluginRegistryInput,
    PluginRegistryInstall, PluginRegistryKey, PluginRegistryList, PluginRegistryListing, PluginSignIn, PluginStatus,
};
pub use readers::{
    AdminCredential, AdminCredentialKind, AdminCredentialState, AdminDevice, AdminReader, AdminReaders,
    AdminRoleChange, ApiKey, ApiKeyCreated, ApiKeyInput, ApiKeyInputScopesItem, ApiKeyLibrary, ApiKeyList, ApiKeyUse,
    Approval, CuratorGrant, CuratorGrantUpdate, GroupPermission, IdentitySetup, IdentitySetupChange, PersonRole,
    ReaderInvitation, ReaderPermissions, ReaderPermissionsPage, ReaderPermissionsPageLibrariesItem, ReaderUsage,
};
pub use server::{
    AdminOverview, FeedbackChange, FeedbackChangeState, FeedbackList, FeedbackReply, ServerHealth, ServerJob,
    ServerJobActionsItem, ServerJobState, ServerJobs, ServerSettings, ServerSettingsReaderOpenCode, SettingInfo,
    SettingSpec, SettingType, SettingsChange, SetupChange, SetupFound, SetupProgress, SetupStep,
};
pub use updates::{
    AutomaticUpdates, ServerBack, ServerChange, ServerChangeKind, ServerChangeState, ServerFault, ServerInstall,
    ServerUpdate, ServerVersionChoice,
};
pub use upkeep::{
    BackupEffects, BackupOrigin, RestoreStatus, RestoreStatusState, SavedBackup, ServerAlert, ServerAlerts,
    ServerBackups, ServerGlance, ServerGlanceBackups, ServerGlanceClock,
};

pub(super) fn register_access(registry: &mut crate::wire::Registry) {
    access::register(registry);
}

pub(super) fn register_pages(registry: &mut crate::wire::Registry) {
    registry.include::<AdminAiTasks>();
    registry.include::<AdminCredential>();
    registry.include::<AdminDevice>();
    registry.include::<AdminHome>();
    registry.include::<AdminHomeChange>();
    registry.include::<AdminHomeDate>();
    registry.include::<AdminHomeDateInput>();
    registry.include::<AdminHomeEdition>();
    registry.include::<AdminHomeRow>();
    registry.include::<AdminHomeTheme>();
    registry.include::<AdminLibraries>();
    registry.include::<AdminLibrary>();
    registry.include::<AdminMetadataJob>();
    registry.include::<AdminMetadataJobs>();
    registry.include::<AdminOverview>();
    registry.include::<AdminReader>();
    registry.include::<AdminReaders>();
    registry.include::<AdminRoleChange>();
}

pub(super) fn register_keys(registry: &mut crate::wire::Registry) {
    registry.include::<ApiKey>();
    registry.include::<ApiKeyCreated>();
    registry.include::<ApiKeyInput>();
    registry.include::<ApiKeyLibrary>();
    registry.include::<ApiKeyList>();
    registry.include::<ApiKeyUse>();
}
