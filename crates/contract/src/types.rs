mod admin;
mod agent_requests;
mod assistant;
mod audiobooks;
mod auth;
mod authors;
mod books;
mod capabilities;
mod common;
mod devices;
mod diagnostics;
mod display;
mod editions;
mod folders;
mod genres;
mod helpers;
mod highlights;
mod home;
mod loans;
mod me;
mod metadata;
mod music;
mod note_drafts;
mod note_pages;
mod notebook;
mod notes;
mod pairings;
mod plugin_views;
mod providers;
mod reader;
mod release;
mod screen;
mod search;
mod series;
mod setup;
mod showcase;
mod signed_in;
mod sources;
mod speech;
mod tidy;
mod video;
mod voice;

pub use admin::{
    AddressChoice, AddressPhase, AddressReach, AdminAccess, AdminAccountCreated, AdminAccountRequest, AdminAiTasks,
    AdminApproval, AdminApprovalFinish, AdminApprovalRequest, AdminApprovalRequests, AdminApprovalStatus,
    AdminCredential, AdminCredentialKind, AdminCredentialState, AdminDecision, AdminDecisionChoice, AdminDevice,
    AdminDeviceSecret, AdminHome, AdminHomeChange, AdminHomeDate, AdminHomeDateInput, AdminHomeEdition,
    AdminHomeEditionSource, AdminHomeRow, AdminHomeTheme, AdminLibraries, AdminLibrary, AdminLibraryState,
    AdminMetadataJob, AdminMetadataJobs, AdminOpenRequest, AdminOverview, AdminReader, AdminReaders, AdminRoleChange,
    AdminTrustRequest, AgentDownloadApproval, AgentImage, AgentRecipe, AgentRecipeOrigin, AgentRecipeProblem,
    AgentRecipeRegistry, AgentRecipeRegistryInput, AgentRecipes, AgentRun, AgentRunKind, AgentRunOutcome,
    AgentRuntimeStatus, AgentRuntimeStatusUpdates, ApiKey, ApiKeyCreated, ApiKeyInput, ApiKeyInputScopesItem,
    ApiKeyLibrary, ApiKeyList, ApiKeyUse, Approval, AutomaticUpdates, BackupCopies, BackupCopy, BackupCopyRestore,
    BackupCopySearch, BackupEffects, BackupOrigin, BackupStorage, BackupStorageChange, BackupStorageSaved,
    ContainerEngine, ContainerEngineKind, CopyFetch, CopyProblem, CopyProgress, CuratorGrant, CuratorGrantUpdate,
    EgressRefusalView, EgressView, EgressViewState, FeedbackChange, FeedbackChangeState, FeedbackList, FeedbackReply,
    GroupPermission, HarnessCheck, HarnessCheckOutcome, HarnessInstall, HarnessInstallPhase, HarnessReadiness,
    HarnessReadinessState, IdentitySetup, IdentitySetupChange, LibraryChange, LibraryConfiguration, LibraryConfigured,
    LibraryKind, LibraryOrder, LocalProviderGrant, LocalProviderGrantUpdate, Marketplace, MarketplaceCategory,
    MarketplaceGet, MarketplaceItem, MarketplaceProgram, MarketplaceProgress, MarketplaceRelease, MarketplaceState,
    MarketplaceStep, MarketplaceStepName, MarketplaceStepState, MarketplaceUnread, MatchBook, ModelOption, NewLibrary,
    PersonRole, PluginChange, PluginChangeHow, PluginChannel, PluginContract, PluginData, PluginDeclaration,
    PluginDeveloper, PluginDeveloperChange, PluginFolder, PluginFolderChoice, PluginFolders, PluginInfo, PluginList,
    PluginNeed, PluginPayer, PluginProblem, PluginProgram, PluginPullAccess, PluginRegistry, PluginRegistryEntry,
    PluginRegistryEntryAction, PluginRegistryInput, PluginRegistryInstall, PluginRegistryKey, PluginRegistryList,
    PluginRegistryListing, PluginSignIn, PluginStatus, PluginUpdate, PluginUpdateFailure, PluginUpdateKind,
    PluginUpdateLater, PluginUpdates, PluginUpdatesChange, PluginUpdatesStarted, ProviderId, ReaderInvitation,
    ReaderPermissions, ReaderPermissionsPage, ReaderPermissionsPageLibrariesItem, ReaderUsage, RecoveryKeyConfirmation,
    RestoreStatus, RestoreStatusState, SavedBackup, SentCopy, ServerAddress, ServerAlert, ServerAlerts, ServerBack,
    ServerBackups, ServerChange, ServerChangeKind, ServerChangeState, ServerFault, ServerGlance, ServerGlanceBackups,
    ServerGlanceClock, ServerHealth, ServerInstall, ServerJob, ServerJobActionsItem, ServerJobState, ServerJobs,
    ServerSettings, ServerSettingsReaderOpenCode, ServerUpdate, ServerVersionChoice, SettingInfo, SettingSpec,
    SettingType, SettingsChange, SetupChange, SetupFound, SetupProgress, SetupStep, SourceReplacementInput,
    SourceReplacementPreview, SourceReplacementPreviewArchived, SourceReplacementResult, TrustedAdminDevice,
    TrustedAdminDevices, UsageSpend, UsageSummary, UsageSummaryCostsItem, UsageSummaryLimits, WorkMatches,
    WorkMatchesDecisionsItem, WorkMatchesDecisionsItemDecision, WorkMatchesLinksItem, WorkMatchesLinksItemLink,
    WorkMatchesSuggestionsItem, WorkMatchesSuggestionsItemReason, WorkPair, WorkSplit,
};
pub use agent_requests::{AgentApproval, AgentAsk, AgentCode, AgentExchange, AgentOffer, AgentRequest};
pub use assistant::{
    AssistantActionReceipt, AssistantCandidateOption, AssistantCitation, AssistantTurnRequest, AssistantTurnResponse,
};
pub use audiobooks::{
    Audiobook, AudiobookChapter, AudiobookDetails, AudiobookList, AudiobookPart, AudiobookPlace, AudiobookPlaceSave,
    AudiobookState, BookRecording, ChapterCorrection, ChapterCorrectionKind, CorrectedChapters,
    DisplayAudiobookPlaceSave, DisplayAudiobookPlaceSaved, StaleAudiobookPlace,
};
pub use auth::{
    AccountEnrollment, AccountFinish, AccountInvitationRequest, AccountLogin, AccountRecovery, AccountRecoveryCode,
    NewPasswordRequest, OidcMethod, PasskeyChallenge, PasskeyFinish, PasskeyPassword, SignInMethods,
};
pub use authors::{
    AdminAuthor, Author, AuthorBiography, AuthorBiographyText, AuthorChoice, AuthorChoices, AuthorDetail, AuthorFact,
    AuthorFactKind, AuthorFactValue, AuthorFacts, AuthorFound, AuthorPortrait, AuthorSource, AuthorSourceKind,
    AuthorYears, Authors,
};
pub use books::{
    Arriving, AskAnswer, AskMoment, AskNote, AskPart, AskPartBarsItem, AskPartQuizItem, AskRequest, AskTab,
    AskTabEntriesItem, BookAbout, BookAuthor, BookCatchUp, BookCopy, BookDetail, BookEnrichment, BookFoundCover,
    BookFoundCoverKind, BookLoans, BookOwnCover, BookSeries, CatalogProgress, CatchUpAsk, CatchUpChapter, CatchUpLine,
    CatchUpPerson, CatchUpPlace, CatchUpPlain, CatchUpRemark, CatchUpState, CatchUpTold, Challenge, ChapterDebrief,
    ChapterPeople, ChapterPeopleState, ChapterPerson, ChapterQuestion, ChapterQuestionAnswer, ChapterQuestionBack,
    ChapterQuestionShown, ChapterQuestions, ContentsEntry, CoverBook, CoverChoice, CoverState, DebriefMoment,
    LendInput, LentLoan, LetterAt, LoanCandidate, NextIssue, NoteReview, NoteReviews, NoteSpot, PlaceElsewhere,
    PreparedStudy, PrintedStart, ReaderBookmark, ReaderBookmarkInput, ReaderBookmarks, ReaderNote, ReaderNoteInput,
    ReaderNotes, ReadingCopy, ReadingReach, RecapBoundary, RecapScopes, SavedParagraph, SectionInfo, Shelf, ShelfBook,
    ShelfBookRating, ShelfBookStatus, ShelfCounts, StudyBlock, StudyCost, StudyPage, StudyRecord, StudyRequest,
    StudyRun, StudySave, StudySaveFormat, StudySource, Suggestion, SuggestionFields, Suggestions, TestChapter,
    TestChoice, TestJudge, TestJudged, TestJudging, TestKind, TestQuestion, TestRound, TestSpan, TrialChoice,
    WordLocation, WordLookup, WordMoment, WordRequest, XrayDescription, XrayEntry, XrayEntryKind, XrayIndex, XrayLink,
    XrayMoment, XrayOffer, XrayPerson,
};
pub use capabilities::Features;
pub use common::{Error, PushMessage, PushMessageKind};
pub use devices::{
    DisplayDevices, RemoteCommandInput, RemoteField, RemoteFilm, RemoteHandoff, RemoteNow, RemoteScreen, RemoteScreens,
    RemoteTrack,
};
pub use diagnostics::{
    DevelopmentMode, DeviceActionKind, DeviceReport, DeviceReportApp, DeviceReportKind, DeviceReports,
    DeviceReportsTaken, ProblemCode, ProblemStep, ReaderDiagnostics, ServerDiagnostics, ServerProblem,
    ServerProblemDetail, ServerTiming, TelemetryCollector, TelemetryCollectorInput,
};
pub use display::{
    DisplayBookOpen, DisplayNowInput, DisplayNowReply, DisplayPhone, DisplayProgressSave, DisplayReading,
    DisplaySaveReply, DisplaySectionContent, DisplaySectionInfo, DisplayStateInput, DisplayWaiting, NoteDraft,
    RemoteCommand, StudyOperation,
};
pub use editions::{
    BlockDescriptor, ChapterCompleteInput, ChapterCompleteInputMode, ChapterMarkup, Checkpoint, CheckpointRecoveryCode,
    CheckpointRecoveryInput, CheckpointRecoveryPreview, CheckpointRequest, CompletedChapter, CompletedChapterMode,
    CompletedChapters, DisplayCommand, DisplayReadingInput, DisplayRevision, EnrichmentEditRequest, EnrichmentField,
    EnrichmentProjection, ExportLink, PdfLayout, PdfPage, PdfWord, PdfWords, PublicationMetadata,
    PublicationMetadataExport, ReadingAck, ReadingBatch, ReadingEvidence, ReadingEvidenceRangesItem, ReadingManifest,
    ReadingMark, ReadingMarkKind, ReadingWriter, ReadingWriterInput, SharedCommand, SharedCommandAction, SharedReply,
    SharedSnapshot, SharedSnapshotPending, SharedSnapshotWriter, SharedStart, SharedText, StaleCheckpoint,
    StudyJobStatus, StudyNote, StudyNoteChange, StudyNoteInput, StudyNoteRevision, StudyPrompt, TextBlock,
};
pub use folders::{
    FolderDone, FolderEdit, FolderEntry, FolderFile, FolderIdentifier, FolderMetadata, FolderPatch, FolderScan,
    FolderSource, FolderUpload,
};
pub use genres::{Genre, Genres};
pub use helpers::{
    AdminHelpers, AdminHelpersChange, AdminHelpersReader, Helper, HelperBook, HelperCard, HelperChange, HelperClock,
    HelperDiary, HelperDiaryEntry, HelperEdit, HelperExample, HelperHistory, HelperKeep, HelperOption, HelperPress,
    HelperPressed, HelperPreview, HelperQuote, HelperRow, HelperRun, HelperRunEnded, HelperRunUndo, HelperSentence,
    HelperState, HelperTry, HelperTurn, HelperTurnKind, HelperVersion, HelperWord, Helpers, HomeHelper, HomeHelpers,
};
pub use highlights::{
    HighlightBookCount, HighlightEntry, HighlightExportRequest, HighlightExportRequestFormat, HighlightFilter,
    HighlightPage,
};
pub use home::{
    CatchUp, CatchUpKind, Home, HomeBook, HomeHighlight, HomeNote, HomeNoteKind, HomeReturning, HomeShelf,
    HomeShelfAccent, HomeShelfId, Passage,
};
pub use loans::BorrowedLoan;
pub use me::{
    AddedBook, AddedBookAbout, AddedBookAnswer, AddedBookAudience, AddedBookAudienceInput, AddedBookCandidate,
    AddedBookChange, AddedBookChangeKind, AddedBookDetail, AddedBookDetailInput, AddedBookDetailSource,
    AddedBookDetailSourceKind, AddedBookDetails, AddedBookDetailsLibrary, AddedBookFitted, AddedBookFound,
    AddedBookIdentifier, AddedBookIdentity, AddedBookInput, AddedBookLimits, AddedBookLookup, AddedBookNotLookedUp,
    AddedBookOf, AddedBookPlace, AddedBookQuestion, AddedBookReason, AddedBookSearch, AddedBookSearched,
    AddedBookSeries, AddedBookState, AddedBookWhy, AddedBooks, AgentActivity, AgentToken, AgentTokenChange,
    AgentTokenCreated, AgentTokenInput, AgentTokenList, AiAccess, AiAccount, AiAccountState, AiAction, AiAgreement,
    AiAnswer, AiBookSpace, AiCode, AiConnection, AiConnectionMethod, AiConnectionState, AiConnections, AiContext,
    AiDisclosure, AiDisconnected, AiHandoff, AiHandoffRedeem, AiKnown, AiKnownChange, AiKnownSource, AiMessage,
    AiMessageRole, AiModel, AiModelAccount, AiModelChoice, AiModelFavorites, AiModels, AiMovedChats, AiPart,
    AiPartSource, AiPartState, AiPartType, AiProject, AiProjectBook, AiProjectChange, AiProjectSpace, AiProjects,
    AiQuestion, AiQuestionLink, AiQuestionState, AiQueue, AiReadEntry, AiReadLog, AiRefusal, AiRefusalReason, AiScope,
    AiSend, AiSendResult, AiSent, AiSignInEvent, AiSignInEventKind, AiSignInProgress, AiSignInProgressState,
    AiSignInStarted, AiSpaceNote, AiSpaceNotes, AiStep, AiStepKind, AiTask, AiTaskError, AiTaskEvent,
    AiTaskEventSource, AiTaskEventType, AiTaskKind, AiTaskOrigin, AiTaskProvider, AiTaskStatus, AiTaskStoppedBy,
    AiTasks, AiThread, AiThreadChange, AiThreadPage, AiThreads, AiToolCall, AiUnresolved, Automation, AutomationChange,
    AutomationChangeEventsItem, AutomationCreated, AutomationDeliveries, AutomationDelivery, AutomationDeliveryState,
    AutomationEventsItem, AutomationInput, AutomationInputEventsItem, AutomationInputTarget, AutomationList,
    AutomationResult, AutomationResultState, AutomationTarget, AutomationTarget2, AutomationTargetEventsItem,
    AutomationTestResult, AutomationTestResultState, BookHistory, BookMarks, BookMarksChange, BookPrivacy,
    ConsentChange, ConsentTerms, CredentialInput, CredentialList, CredentialSlot, CredentialSlotKind,
    CredentialSlotMethod, CredentialStatus, CredentialStatusKind, CredentialStatusMethod, CredentialStatusState,
    ExportOptions, ExportOptionsFormat, FeedbackInput, FeedbackInputKind, FeedbackItem, FeedbackItemKind,
    FeedbackItemState, FinishChange, FinishDates, FontRename, GoalsChange, ImportReport, Inbox, InboxItem,
    InboxItemKind, IntelligenceChange, IntelligencePreferences, IntelligenceState, LibraryAccount, LibraryAccountState,
    LibraryAccounts, ModelReceipt, ModelReceiptCharge, ModelReview, NewAiProject, NewAiThread, Owner, PushConfig,
    PushDeviceInput, PushDeviceInputForm, PushDeviceInputTransport, PushTestResult, ReadAloudReceipt, Reader,
    ReaderData, ReaderFont, ReaderFontFormat, ReaderFonts, ReaderPlugin, ReaderPluginChange, ReaderPlugins,
    ReaderPreferences, ReaderPreferencesChange, ReaderShelf, ReaderShelfKind, ReaderShelfSort, ReaderShelves,
    ReaderSignIn, ReaderSignInLinked, ReadingAppCreated, ReadingAppDownload, ReadingAppInput, ReadingAppList,
    ReadingAppPassword, ReadingDay, ReadingGoals, ReadingListAdd, ReadingListDetail, ReadingListSummary, ReadingLists,
    ReadingStats, ReadingStreak, ReceiptResolution, SharedBook, ShelfBooksChange, ShelfInput, ShelfInputKind,
    ShelfInputSort, ShelfLibrary, ShelfOrder, ShelfPreview, ShelfRules, ShelfRulesFormatsItem, ShelfRulesRatingsItem,
    ShelfRulesStatesItem, SpendBounds, SpendConsent, StatsPeriod, UpNextOrder, VoiceAvailability,
};
pub use metadata::{
    CreateMetadataBatchRequest, CreateMetadataScheduleRequest, DeletedScheduleView, MetadataBatchList,
    MetadataBatchStatus, MetadataExportRequest, MetadataImportSummary, MetadataJobSummary, MetadataScheduleView,
    MetadataSelectionItem, UpdateMetadataScheduleRequest,
};
pub use music::{
    AdminMusic, AdminMusicSource, BookMusic, BookMusicChange, BookMusicSet, ChapterMusic, MusicAction,
    MusicCapabilities, MusicChapterChange, MusicChoice, MusicChoiceKind, MusicCommand, MusicDestination,
    MusicDestinationChoice, MusicDestinations, MusicDetails, MusicFollowed, MusicItem, MusicItemKind, MusicPage,
    MusicPlaying, MusicReaders, MusicRepeat, MusicSource, MusicSources,
};
pub use note_drafts::NoteDrafts;
pub use note_pages::{
    BookJournal, NewerNoteRule, NoteAuthor, NoteBlock, NoteBlockChapter, NoteBlockInput, NoteChangeBlock,
    NoteInsertBlock, NoteMoveBlock, NoteOperation, NotePage, NotePageCard, NotePageChange, NotePageChangeOrigin,
    NotePageChanged, NotePageConflict, NotePageEdit, NotePageHistory, NotePageInput, NotePageKept, NotePageLink,
    NotePageTouched, NotePageUndone, NotePages, NotePair, NotePairSide, NoteQuestion, NoteRemoveBlock, NoteRule,
    NoteRuleInput, NoteScrap, NoteSetKind, NoteSetLayout, NoteSetTitle, NoteSource, NoteSpan, NoteTrial, NoteTrialKept,
    NoteTrialRequest, NoteUnnumbered, NotebookBook, NotebookHome, NotebookInsight, NotebookLayoutInput, NotebookWay,
    OnePageRequest,
};
pub use notebook::{CardGrade, CardReview, DisplayCinemaNote, NotebookPage};
pub use notes::{
    AcceptSuggestions, NotePlace, NoteRestore, NoteRevision, NoteRevisions, NoteSearchHit, NoteSuggestion,
    NoteSuggestions, ReaderNoteChange, SuggestionsAccepted,
};
pub use pairings::{
    DisplayAi, DisplayApproval, DisplayAskFirst, DisplayCandidate, DisplayCode, DisplayDevice, DisplayExchange,
    DisplayRequest, DisplayTurn, DisplayTurnAnswer,
};
pub use plugin_views::{PluginViewOut, PluginViewOutNode, PluginViews, ViewActionInput, ViewActionInputSlot};
pub use providers::ProviderDescriptor;
pub use reader::ReaderCapabilities;
pub use release::ServerRelease;
pub use screen::{
    BookFilm, BookScreen, BookTrailer, BookTrailers, ScreenFilm, ScreenFilmNamed, ScreenFilms, ScreenIdentifier,
    ScreenIdentifierKind, ScreenKind, ScreenLink, ScreenLinkAbout, ScreenLinkChange, ScreenLinkNew, ScreenLinks,
    ScreenRelation,
};
pub use search::{PersonResult, PersonResultKind, SearchResults};
pub use series::{SeriesDetail, SeriesGroup, SeriesGroupStatus, SeriesGroups, SeriesSummaryOf};
pub use setup::{ClaimRequest, SetupStatus, SetupStatusState};
pub use showcase::Showcase;
pub use signed_in::{
    DeviceName, HouseholdDevice, HouseholdDevices, SessionState, SessionStatus, SignOutOthers, SignedInDevice,
    SignedInDeviceKind, SignedInDevices,
};
pub use sources::{OutsideProgress, OutsideSource, OutsideSourceOrder, OutsideSourceSwitch, OutsideSources};
pub use speech::{
    SpeechConsent, SpeechPassage, SpeechService, SpeechServiceChange, SpeechSpeaker, SpeechSpeakers, SpeechTimedStart,
    SpeechTimedWords, SpeechVoice, SpeechVoices, SpeechWord,
};
pub use tidy::{
    AdminTidy, TidyAbout, TidyCertainty, TidyChoice, TidyJoin, TidyOutcome, TidyReason, TidyReasonKind, TidySide,
    TidyStep, TidySuggestion,
};
pub use video::{
    AdminVideo, AdminVideoSection, AdminVideoSource, VideoBook, VideoCard, VideoCards, VideoFile, VideoHistory,
    VideoKind, VideoLine, VideoMark, VideoOffTvChange, VideoPart, VideoPicture, VideoPictureKind, VideoPlace,
    VideoPlay, VideoPlayRequest, VideoReaders, VideoReport, VideoSeason, VideoShelf, VideoSubtitleFile,
    VideoSubtitleTrack, VideoSubtitles, VideoWatched, VideoWatchedChange, VideoWithin, VideoWork,
};
pub use voice::agents::{
    OwnerVoice, OwnerVoiceChange, VoiceAgentChange, VoiceAgentInfo, VoiceAgentName, VoiceAgents, VoiceFirstAgent,
    VoiceProblem, VoiceSampleRequest, VoiceService, VoiceServiceChange, VoiceTest,
};
pub use voice::{
    VoiceAction, VoiceAnswer, VoiceAt, VoiceCancel, VoiceCard, VoiceChooseReplies, VoiceClientMessage, VoiceConfirm,
    VoiceConnected, VoiceDenied, VoiceDropped, VoiceEnd, VoiceEnded, VoiceHeard, VoiceListen, VoiceLooking,
    VoiceMissed, VoiceOpen, VoiceOutOfSight, VoiceOutcome, VoicePage, VoicePainted, VoicePerformed, VoicePlace,
    VoicePlayed, VoicePurpose, VoiceQuestion, VoiceReceipt, VoiceReplies, VoiceSaved, VoiceServerMessage, VoiceShow,
    VoiceSpan, VoiceSpeaking, VoiceStep, VoiceStopped, VoiceText, VoiceThinking, VoiceTouch, VoiceUnclear,
    VoiceWorking, VoiceWrote,
};

pub fn register_all(registry: &mut crate::wire::Registry) {
    register_ac_to_ap(registry);
    register_as_to_de(registry);
    register_di_to_lo(registry);
    register_ma_to_pu(registry);
    register_re_to_sa(registry);
    register_se_to_sp(registry);
    books::register_questions_and_words(registry);
    editions::register(registry);
    display::register(registry);
    folders::register(registry);
    helpers::register(registry);
    home::register(registry);
    highlights::register(registry);
    metadata::register(registry);
    note_pages::register(registry);
    notebook::register(registry);
    speech::register(registry);
    music::register(registry);
    audiobooks::register(registry);
    plugin_views::register(registry);
    setup::register(registry);
    signed_in::register(registry);
    screen::register(registry);
    video::register(registry);
    tidy::register(registry);
    admin::register_access(registry);
    voice::agents::register(registry);
    register_sr_to_wo(registry);
}

fn register_ac_to_ap(registry: &mut crate::wire::Registry) {
    registry.include::<AcceptSuggestions>();
    admin::register_pages(registry);
    registry.include::<AgentActivity>();
    registry.include::<AgentImage>();
    registry.include::<AgentRun>();
    registry.include::<AgentRuntimeStatus>();
    registry.include::<AgentToken>();
    registry.include::<AgentTokenChange>();
    registry.include::<AgentTokenCreated>();
    registry.include::<AgentTokenInput>();
    registry.include::<AgentTokenList>();
    me::register_ai(registry);
    admin::register_keys(registry);
}

fn register_as_to_de(registry: &mut crate::wire::Registry) {
    registry.include::<Approval>();
    registry.include::<AskAnswer>();
    registry.include::<AskMoment>();
    registry.include::<AskNote>();
    registry.include::<AskPart>();
    registry.include::<AskRequest>();
    registry.include::<AskTab>();
    registry.include::<AssistantActionReceipt>();
    registry.include::<AssistantCandidateOption>();
    registry.include::<AssistantCitation>();
    registry.include::<AssistantTurnRequest>();
    registry.include::<AssistantTurnResponse>();
    registry.include::<Author>();
    registry.include::<AuthorDetail>();
    registry.include::<Authors>();
    registry.include::<Automation>();
    registry.include::<AutomationChange>();
    registry.include::<AutomationCreated>();
    registry.include::<AutomationDeliveries>();
    registry.include::<AutomationDelivery>();
    registry.include::<AutomationInput>();
    registry.include::<AutomationList>();
    registry.include::<AutomationResult>();
    registry.include::<AutomationTarget>();
    registry.include::<AutomationTestResult>();
    registry.include::<BookAbout>();
    registry.include::<BookAuthor>();
    registry.include::<BookCopy>();
    registry.include::<BookDetail>();
    registry.include::<BookEnrichment>();
    registry.include::<BookHistory>();
    registry.include::<BookLoans>();
    registry.include::<BookOwnCover>();
    registry.include::<BookFoundCover>();
    registry.include::<BookFoundCoverKind>();
    registry.include::<BookMarks>();
    registry.include::<BookMarksChange>();
    registry.include::<BookPrivacy>();
    registry.include::<BookSeries>();
    registry.include::<BorrowedLoan>();
    registry.include::<Arriving>();
    registry.include::<CatalogProgress>();
    registry.include::<Challenge>();
    registry.include::<ChapterDebrief>();
    registry.include::<ConsentChange>();
    registry.include::<ConsentTerms>();
    registry.include::<ContainerEngine>();
    registry.include::<CoverBook>();
    registry.include::<CoverChoice>();
    registry.include::<CredentialInput>();
    registry.include::<CredentialList>();
    registry.include::<CredentialSlot>();
    registry.include::<CredentialStatus>();
    registry.include::<CuratorGrant>();
    registry.include::<CuratorGrantUpdate>();
    registry.include::<DebriefMoment>();
}

fn register_di_to_lo(registry: &mut crate::wire::Registry) {
    registry.include::<DisplayApproval>();
    pairings::register(registry);
    registry.include::<DisplayDevices>();
    registry.include::<DisplayExchange>();
    registry.include::<DisplayRequest>();
    registry.include::<EgressRefusalView>();
    registry.include::<EgressView>();
    registry.include::<Error>();
    registry.include::<ExportOptions>();
    registry.include::<Features>();
    registry.include::<FeedbackChange>();
    registry.include::<FeedbackInput>();
    registry.include::<FeedbackItem>();
    registry.include::<FeedbackList>();
    registry.include::<FeedbackReply>();
    registry.include::<FinishChange>();
    registry.include::<FinishDates>();
    registry.include::<FontRename>();
    registry.include::<GoalsChange>();
    registry.include::<GroupPermission>();
    registry.include::<HarnessCheck>();
    registry.include::<HarnessInstall>();
    registry.include::<HarnessReadiness>();
    registry.include::<IdentitySetup>();
    registry.include::<IdentitySetupChange>();
    registry.include::<ImportReport>();
    registry.include::<Inbox>();
    registry.include::<InboxItem>();
    registry.include::<IntelligenceChange>();
    registry.include::<IntelligencePreferences>();
    registry.include::<IntelligenceState>();
    registry.include::<LendInput>();
    registry.include::<LentLoan>();
    registry.include::<LibraryAccount>();
    registry.include::<LibraryAccounts>();
    registry.include::<LibraryChange>();
    registry.include::<LibraryConfiguration>();
    registry.include::<LibraryConfigured>();
    registry.include::<LibraryKind>();
    registry.include::<LibraryOrder>();
    registry.include::<LoanCandidate>();
    registry.include::<LocalProviderGrant>();
    registry.include::<LocalProviderGrantUpdate>();
}

fn register_ma_to_pu(registry: &mut crate::wire::Registry) {
    registry.include::<MatchBook>();
    registry.include::<ModelOption>();
    registry.include::<ModelReceipt>();
    registry.include::<ReadAloudReceipt>();
    registry.include::<ModelReview>();
    registry.include::<NewAiProject>();
    registry.include::<NewAiThread>();
    registry.include::<NewLibrary>();
    registry.include::<NextIssue>();
    registry.include::<NoteDraft>();
    registry.include::<NoteDrafts>();
    registry.include::<NotePlace>();
    registry.include::<NoteRestore>();
    registry.include::<NoteReview>();
    registry.include::<NoteReviews>();
    registry.include::<NoteRevision>();
    registry.include::<NoteRevisions>();
    registry.include::<NoteSearchHit>();
    registry.include::<NoteSpot>();
    registry.include::<NoteSuggestion>();
    registry.include::<NoteSuggestions>();
    registry.include::<OidcMethod>();
    registry.include::<Owner>();
    registry.include::<PersonResult>();
    registry.include::<PluginInfo>();
    registry.include::<PluginFolder>();
    registry.include::<PluginFolderChoice>();
    registry.include::<PluginFolders>();
    registry.include::<PluginNeed>();
    registry.include::<PluginList>();
    registry.include::<PluginDeveloper>();
    registry.include::<PluginContract>();
    registry.include::<PluginData>();
    registry.include::<PluginDeclaration>();
    registry.include::<PluginProgram>();
    registry.include::<PluginDeveloperChange>();
    registry.include::<PluginPayer>();
    registry.include::<PluginSignIn>();
    registry.include::<PluginProblem>();
    registry.include::<PluginRegistry>();
    registry.include::<PluginRegistryEntry>();
    registry.include::<PluginPullAccess>();
    registry.include::<PluginRegistryInput>();
    registry.include::<PluginRegistryInstall>();
    registry.include::<PluginRegistryKey>();
    registry.include::<PluginRegistryList>();
    registry.include::<PluginRegistryListing>();
    registry.include::<PluginStatus>();
    registry.include::<ProviderDescriptor>();
    registry.include::<ProviderId>();
    registry.include::<PushConfig>();
    registry.include::<PushDeviceInput>();
    registry.include::<PushMessage>();
    registry.include::<PushTestResult>();
}

fn register_re_to_sa(registry: &mut crate::wire::Registry) {
    registry.include::<Reader>();
    registry.include::<ReaderBookmark>();
    registry.include::<ReaderBookmarkInput>();
    registry.include::<ReaderBookmarks>();
    registry.include::<ReaderCapabilities>();
    registry.include::<ReaderData>();
    me::include_added_books(registry);
    me::include_fitted_books(registry);
    registry.include::<ReaderFont>();
    registry.include::<ReaderFonts>();
    registry.include::<ReaderInvitation>();
    registry.include::<ReaderNote>();
    registry.include::<ReaderNoteChange>();
    registry.include::<ReaderNoteInput>();
    registry.include::<ReaderNotes>();
    registry.include::<ReaderPermissions>();
    registry.include::<ReaderPermissionsPage>();
    registry.include::<ReaderPlugin>();
    registry.include::<ReaderPluginChange>();
    registry.include::<ReaderPlugins>();
    registry.include::<ReaderPreferences>();
    registry.include::<ReaderPreferencesChange>();
    registry.include::<ReaderShelf>();
    registry.include::<ReaderShelves>();
    registry.include::<ReaderSignIn>();
    registry.include::<ReaderUsage>();
    registry.include::<ReadingAppCreated>();
    registry.include::<ReadingAppDownload>();
    registry.include::<ReadingAppInput>();
    registry.include::<ReadingAppList>();
    registry.include::<ReadingAppPassword>();
    registry.include::<ReadingCopy>();
    registry.include::<ReadingDay>();
    registry.include::<ReadingGoals>();
    registry.include::<ReadingListAdd>();
    registry.include::<ReadingListDetail>();
    registry.include::<ReadingListSummary>();
    registry.include::<ReadingLists>();
    registry.include::<ReadingReach>();
    registry.include::<ReadingStats>();
    registry.include::<ReadingStreak>();
    registry.include::<RecapBoundary>();
    registry.include::<RecapScopes>();
    registry.include::<ReceiptResolution>();
    registry.include::<RemoteCommand>();
    devices::register(registry);
    registry.include::<SavedParagraph>();
}

fn register_se_to_sp(registry: &mut crate::wire::Registry) {
    registry.include::<SearchResults>();
    registry.include::<SectionInfo>();
    registry.include::<ContentsEntry>();
    registry.include::<PlaceElsewhere>();
    registry.include::<PrintedStart>();
    registry.include::<SeriesDetail>();
    registry.include::<SeriesGroup>();
    registry.include::<SeriesGroups>();
    registry.include::<ServerHealth>();
    registry.include::<ServerJob>();
    registry.include::<ServerJobs>();
    registry.include::<ServerRelease>();
    registry.include::<ServerSettings>();
    registry.include::<SettingInfo>();
    registry.include::<SettingSpec>();
    registry.include::<SettingType>();
    registry.include::<SettingsChange>();
    registry.include::<SetupChange>();
    registry.include::<SetupFound>();
    registry.include::<SetupProgress>();
    registry.include::<SetupStep>();
    registry.include::<SharedCommand>();
    registry.include::<SharedReply>();
    registry.include::<SharedSnapshot>();
    registry.include::<SharedStart>();
    registry.include::<SharedText>();
    registry.include::<Shelf>();
    registry.include::<ShelfBook>();
    registry.include::<ShelfBooksChange>();
    registry.include::<LetterAt>();
    registry.include::<ShelfInput>();
    registry.include::<ShelfLibrary>();
    registry.include::<ShelfOrder>();
    registry.include::<ShelfPreview>();
    registry.include::<ShelfRules>();
    registry.include::<Showcase>();
    registry.include::<AccountInvitationRequest>();
    registry.include::<AccountEnrollment>();
    registry.include::<AccountFinish>();
    registry.include::<AccountLogin>();
    registry.include::<AccountRecovery>();
    registry.include::<NewPasswordRequest>();
    registry.include::<AccountRecoveryCode>();
    registry.include::<SignInMethods>();
    registry.include::<SourceReplacementInput>();
    registry.include::<SourceReplacementPreview>();
    registry.include::<SourceReplacementResult>();
    registry.include::<SpendBounds>();
    registry.include::<SpendConsent>();
}

fn register_sr_to_wo(registry: &mut crate::wire::Registry) {
    registry.include::<StatsPeriod>();
    registry.include::<StudyOperation>();
    registry.include::<Suggestion>();
    registry.include::<SuggestionFields>();
    registry.include::<Suggestions>();
    registry.include::<SuggestionsAccepted>();
    registry.include::<TrialChoice>();
    registry.include::<UpNextOrder>();
    registry.include::<UsageSpend>();
    registry.include::<UsageSummary>();
    registry.include::<VoiceAvailability>();
    registry.include::<WorkMatches>();
    registry.include::<WorkPair>();
    registry.include::<WorkSplit>();
}
