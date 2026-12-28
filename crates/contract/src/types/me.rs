mod adding;
pub(super) use adding::include as include_added_books;
pub(super) use fitting::include as include_fitted_books;
mod agent_tokens;
mod ai_connections;
mod ai_models;
mod ai_projects;
mod ai_spaces;
mod ai_tasks;
mod ai_threads;
mod automations;
mod feedback;
mod fitting;
mod notifications;
mod reader;
mod reading;
mod shelves;
mod sign_in;

pub use adding::{
    AddedBook, AddedBookAudience, AddedBookAudienceInput, AddedBookDetail, AddedBookDetailInput, AddedBookDetailSource,
    AddedBookDetailSourceKind, AddedBookDetails, AddedBookDetailsLibrary, AddedBookFound, AddedBookIdentifier,
    AddedBookInput, AddedBookLimits, AddedBookReason, AddedBookSeries, AddedBookState, AddedBooks,
};
pub use agent_tokens::{
    AgentActivity, AgentToken, AgentTokenChange, AgentTokenCreated, AgentTokenInput, AgentTokenList,
};
pub use ai_connections::{
    AiAccess, AiAccount, AiAccountState, AiAgreement, AiAnswer, AiCode, AiConnection, AiConnectionMethod,
    AiConnectionState, AiConnections, AiDisclosure, AiDisconnected, AiHandoff, AiHandoffRedeem, AiQuestion,
    AiQuestionLink, AiQuestionState, AiSignInEvent, AiSignInEventKind, AiSignInProgress, AiSignInProgressState,
    AiSignInStarted, AiUnresolved,
};
pub use ai_models::{
    AiModel, AiModelAccount, AiModelChoice, AiModelFavorites, AiModels, ConsentChange, ConsentTerms,
    IntelligenceChange, IntelligencePreferences, IntelligenceState, ModelReceipt, ModelReceiptCharge, ModelReview,
    ReadAloudReceipt, ReceiptResolution, SpendBounds, SpendConsent,
};
pub use ai_projects::{
    AiMovedChats, AiProject, AiProjectBook, AiProjectChange, AiProjectSpace, AiProjects, NewAiProject,
};
pub use ai_spaces::{AiBookSpace, AiKnown, AiKnownChange, AiKnownSource, AiSpaceNote, AiSpaceNotes};
pub use ai_tasks::{
    AiTask, AiTaskError, AiTaskEvent, AiTaskEventSource, AiTaskEventType, AiTaskKind, AiTaskOrigin, AiTaskProvider,
    AiTaskStatus, AiTaskStoppedBy, AiTasks, AiToolCall,
};
pub use ai_threads::{
    AiAction, AiContext, AiMessage, AiMessageRole, AiPart, AiPartSource, AiPartState, AiPartType, AiQueue, AiReadEntry,
    AiReadLog, AiRefusal, AiRefusalReason, AiScope, AiSend, AiSendResult, AiSent, AiStep, AiStepKind, AiThread,
    AiThreadChange, AiThreadPage, AiThreads, NewAiThread,
};
pub use automations::{
    Automation, AutomationChange, AutomationChangeEventsItem, AutomationCreated, AutomationDeliveries,
    AutomationDelivery, AutomationDeliveryState, AutomationEventsItem, AutomationInput, AutomationInputEventsItem,
    AutomationInputTarget, AutomationList, AutomationResult, AutomationResultState, AutomationTarget,
    AutomationTarget2, AutomationTargetEventsItem, AutomationTestResult, AutomationTestResultState,
};
pub use feedback::{FeedbackInput, FeedbackInputKind, FeedbackItem, FeedbackItemKind, FeedbackItemState};
pub use fitting::{
    AddedBookAbout, AddedBookAnswer, AddedBookCandidate, AddedBookChange, AddedBookChangeKind, AddedBookFitted,
    AddedBookIdentity, AddedBookLookup, AddedBookNotLookedUp, AddedBookOf, AddedBookPlace, AddedBookQuestion,
    AddedBookSearch, AddedBookSearched, AddedBookWhy, SharedBook,
};
pub use notifications::{
    Inbox, InboxItem, InboxItemKind, PushConfig, PushDeviceInput, PushDeviceInputForm, PushDeviceInputTransport,
    PushTestResult,
};
pub use reader::{
    FontRename, Owner, Reader, ReaderData, ReaderFont, ReaderFontFormat, ReaderFonts, ReaderPlugin, ReaderPluginChange,
    ReaderPlugins, ReaderPreferences, ReaderPreferencesChange, VoiceAvailability,
};
pub use reading::{
    BookHistory, BookMarks, BookMarksChange, BookPrivacy, ExportOptions, ExportOptionsFormat, FinishChange,
    FinishDates, GoalsChange, ImportReport, ReadingDay, ReadingGoals, ReadingStats, ReadingStreak, StatsPeriod,
};
pub use shelves::{
    ReaderShelf, ReaderShelfKind, ReaderShelfSort, ReaderShelves, ReadingListAdd, ReadingListDetail,
    ReadingListSummary, ReadingLists, ShelfBooksChange, ShelfInput, ShelfInputKind, ShelfInputSort, ShelfLibrary,
    ShelfOrder, ShelfPreview, ShelfRules, ShelfRulesFormatsItem, ShelfRulesRatingsItem, ShelfRulesStatesItem,
    UpNextOrder,
};
pub use sign_in::{
    CredentialInput, CredentialList, CredentialSlot, CredentialSlotKind, CredentialSlotMethod, CredentialStatus,
    CredentialStatusKind, CredentialStatusMethod, CredentialStatusState, LibraryAccount, LibraryAccountState,
    LibraryAccounts, ReaderSignIn, ReaderSignInLinked, ReadingAppCreated, ReadingAppDownload, ReadingAppInput,
    ReadingAppList, ReadingAppPassword,
};

pub(super) fn register_ai(registry: &mut crate::wire::Registry) {
    registry.include::<AiAccount>();
    registry.include::<AiAction>();
    registry.include::<AiAgreement>();
    registry.include::<AiAnswer>();
    registry.include::<AiBookSpace>();
    registry.include::<AiCode>();
    registry.include::<AiConnection>();
    registry.include::<AiConnections>();
    registry.include::<AiContext>();
    registry.include::<AiDisconnected>();
    registry.include::<AiHandoff>();
    registry.include::<AiHandoffRedeem>();
    registry.include::<AiKnown>();
    registry.include::<AiKnownChange>();
    registry.include::<AiKnownSource>();
    registry.include::<AiMessage>();
    registry.include::<AiModel>();
    registry.include::<AiModelAccount>();
    registry.include::<AiModelChoice>();
    registry.include::<AiModelFavorites>();
    registry.include::<AiModels>();
    registry.include::<AiMovedChats>();
    registry.include::<AiPart>();
    registry.include::<AiProject>();
    registry.include::<AiProjectBook>();
    registry.include::<AiProjectChange>();
    registry.include::<AiProjectSpace>();
    registry.include::<AiProjects>();
    registry.include::<AiQueue>();
    registry.include::<AiReadEntry>();
    registry.include::<AiReadLog>();
    registry.include::<AiRefusal>();
    registry.include::<AiScope>();
    registry.include::<AiSend>();
    registry.include::<AiSendResult>();
    registry.include::<AiSent>();
    registry.include::<AiSignInProgress>();
    registry.include::<AiSignInStarted>();
    registry.include::<AiSpaceNote>();
    registry.include::<AiSpaceNotes>();
    registry.include::<AiStep>();
    registry.include::<AiTask>();
    registry.include::<AiTaskError>();
    registry.include::<AiTaskEvent>();
    registry.include::<AiTaskProvider>();
    registry.include::<AiTasks>();
    registry.include::<AiThread>();
    registry.include::<AiThreadChange>();
    registry.include::<AiThreadPage>();
    registry.include::<AiThreads>();
}
