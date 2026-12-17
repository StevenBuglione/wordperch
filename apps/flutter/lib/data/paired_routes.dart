import 'operation.g.dart';

/// A paired screen must never fall back to a reader or administrator route.
Operation forDisplay(Operation operation) {
  if (operation.path.startsWith('/api/v2/display/') ||
      operation.path == '/api/v2/display') {
    return operation;
  }
  return switch (operation) {
    Operation.requestDisplayPairing ||
    Operation.cancelDisplayPairing ||
    Operation.exchangeDisplayPairing ||
    Operation.showcase ||
    // The public server build is also shown on a paired TV.
    Operation.release ||
    // AiSignInRoutes also authenticates these two with the display cookie.
    Operation.listAiConnections ||
    Operation.startAiHandoff ||
    // PluginRoutes.caller accepts the approving reader's display cookie.
    Operation.pluginViews ||
    Operation.pluginViewAction ||
    Operation.pluginEndpointPost ||
    Operation.showcaseCover ||
    Operation.capabilities => operation,
    Operation.listCredentials => Operation.listDisplayCredentials,
    Operation.readerHome => Operation.displayHome,
    Operation.readerFonts => Operation.displayReaderFonts,
    Operation.readerFontFile => Operation.displayReaderFontFile,
    Operation.readerShelves => Operation.displayReaderShelves,
    Operation.readerShelfInfo => Operation.displayReaderShelfInfo,
    Operation.readerReadingLists => Operation.displayReadingLists,
    Operation.readerReadingList => Operation.displayReadingList,
    Operation.readerReorderUpNext => Operation.displayReorderUpNext,
    Operation.readerShelf => Operation.displayShelf,
    Operation.bookCover => Operation.getDisplayCoversId,
    Operation.readerAuthors => Operation.displayAuthors,
    Operation.readerSeries => Operation.displaySeries,
    Operation.readerAuthorDetail => Operation.displayAuthorDetail,
    Operation.readerSeriesDetail => Operation.displaySeriesDetail,
    Operation.readerSearch => Operation.displaySearch,
    Operation.readerStartOver => Operation.displayStartOver,
    Operation.readerBookDetail => Operation.displayBookDetail,
    Operation.readerBookNotes => Operation.displayBookNotes,
    Operation.readerGradeCard => Operation.displayGradeCard,
    Operation.readerHighlights => Operation.displayHighlights,
    Operation.readerNotebook => Operation.displayNotebook,
    Operation.readerAddNote => Operation.postDisplayBooksIdNotes,
    Operation.readerChapterMarkup => Operation.displayReaderChapterMarkup,
    Operation.readerBookImage => Operation.displayReaderBookImage,
    Operation.readerXray => Operation.displayXray,
    Operation.readerXrayPerson => Operation.displayXrayPerson,
    Operation.readerRequestXrayDescription =>
      Operation.displayRequestXrayDescription,
    Operation.postBooksIdReadToPlace => Operation.postDisplayBooksIdReadToPlace,
    Operation.getEditionsEditionReadRangesReach =>
      Operation.getDisplayEditionsEditionReadRangesReach,
    Operation.getBooksIdDebrief => Operation.displayChapterDebrief,
    Operation.completeChapter => Operation.displayCompleteChapter,
    Operation.getCompletedChapters => Operation.getDisplayCompletedChapters,
    Operation.readerPdfLayout => Operation.displayPdfLayout,
    Operation.readerPdfWords => Operation.displayPdfWords,
    Operation.readerPdfPage => Operation.displayPdfPage,
    Operation.readerNextIssue => Operation.displayNextIssue,
    Operation.readerBookmarks => Operation.displayBookmarks,
    Operation.readerAddBookmark => Operation.displayAddBookmark,
    Operation.readerDeleteBookmark => Operation.displayDeleteBookmark,
    Operation.readerInbox => Operation.displayInbox,
    Operation.readerInboxSeen => Operation.displayInboxSeen,
    Operation.readerData => Operation.displayData,
    Operation.readerAiLog => Operation.displayAiLog,
    Operation.readerSendFeedback => Operation.displaySendFeedback,
    Operation.readingStats => Operation.displayReadingStats,
    Operation.readerBookMarks => Operation.displayBookMarks,
    Operation.readerMarkBook => Operation.displayMarkBook,
    Operation.readerPreferences => Operation.displayPreferences,
    Operation.readerChangePreferences => Operation.displayChangePreferences,
    Operation.followReaderAiTasks => Operation.followDisplayAiTasks,
    Operation.cancelReaderAiTask => Operation.cancelDisplayAiTask,
    Operation.listReaderAiTasks => Operation.listDisplayAiTasks,
    Operation.listReaderAiThreads => Operation.listDisplayAiThreads,
    Operation.createReaderAiThread => Operation.createDisplayAiThread,
    Operation.sendReaderAiMessage => Operation.sendDisplayAiMessage,
    Operation.readReaderAiThread => Operation.readDisplayAiThread,
    Operation.stopReaderAiThread => Operation.stopDisplayAiThread,
    Operation.readerRecapScopes => Operation.displayRecapScopes,
    Operation.readerAsk => Operation.displayAsk,
    Operation.readerStudyPrepare => Operation.displayStudyPrepare,
    Operation.readerSaveParagraph => Operation.displaySaveParagraph,
    Operation.readerStudyRestore => Operation.displayStudyRestore,
    Operation.readerStudyRun => Operation.displayStudyRun,
    Operation.readerStudy => Operation.displayStudy,
    Operation.connectorOperation => Operation.displayStudyStatus,
    Operation.cancelConnectorOperation => Operation.displayStudyCancel,
    Operation.readerCompanionRequest => Operation.displayCompanionRequest,
    Operation.readerCompanionStatus => Operation.displayCompanionStatus,
    Operation.readerCompanionCancel => Operation.displayCompanionCancel,
    Operation.readerIntelligence => Operation.displayIntelligence,
    Operation.changeReaderAiThread => Operation.changeDisplayAiThread,
    Operation.readerAiModels => Operation.displayAiModels,
    Operation.getCheckpoint => Operation.getDisplayEditionsEditionProgress,
    Operation.startReadingWriter =>
      Operation.postDisplayEditionsEditionReadRangesWriter,
    Operation.releaseReadingWriter =>
      Operation.deleteDisplayEditionsEditionReadRangesWriterEpoch,
    Operation.acknowledgeReading =>
      Operation.postDisplayEditionsEditionReadRanges,
    _ => throw UnsupportedError('Unavailable on a shared display'),
  };
}
