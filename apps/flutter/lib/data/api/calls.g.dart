library;

import 'dart:async';
import 'dart:convert';
import 'dart:typed_data';

import '../api.dart';
import 'models.g.dart';

T _decode<T>(T Function() read) {
  try {
    return read();
  } on FormatException {
    throw const ApiFailure(502, 'invalid_response');
  } on TypeError {
    throw const ApiFailure(502, 'invalid_response');
  }
}

Object? _json(Reply reply) => jsonDecode(utf8.decode(reply.bytes));

Object? _line(Uint8List line) => jsonDecode(utf8.decode(line));

final class ApiCalls {
  const ApiCalls(this.api);
  final Api api;

  Future<SetupStatus> setupStatus({String? reader}) async {
    final reply = await api.call(Operation.setupStatus, reader: reader);
    return _decode(() => SetupStatus.fromJson(_json(reply) as Json));
  }

  Future<SetupStatus> claimInstallation({
    required ClaimRequest body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.claimInstallation,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => SetupStatus.fromJson(_json(reply) as Json));
  }

  Future<Reply> currentOwner({String? reader}) async {
    return api.call(Operation.currentOwner, reader: reader);
  }

  Future<void> readerDeleteProfile({String? reader}) async {
    await api.call(Operation.readerDeleteProfile, reader: reader);
  }

  Future<ReaderSignIn> readerSignInMethods({String? reader}) async {
    final reply = await api.call(Operation.readerSignInMethods, reader: reader);
    return _decode(() => ReaderSignIn.fromJson(_json(reply) as Json));
  }

  Future<void> unlinkOidc({String? reader}) async {
    await api.call(Operation.unlinkOidc, reader: reader);
  }

  Future<IntelligenceState> readerIntelligence({
    String? book,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerIntelligence,
      query: {'book': ?book},
      reader: reader,
    );
    return _decode(() => IntelligenceState.fromJson(_json(reply) as Json));
  }

  Future<IntelligenceState> changeReaderIntelligence({
    required IntelligenceChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.changeReaderIntelligence,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => IntelligenceState.fromJson(_json(reply) as Json));
  }

  Future<BookPrivacy> changeBookPrivacy({
    required String id,
    required BookPrivacy body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.changeBookPrivacy,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => BookPrivacy.fromJson(_json(reply) as Json));
  }

  Future<AiTasks> listReaderAiTasks({String? reader}) async {
    final reply = await api.call(Operation.listReaderAiTasks, reader: reader);
    return _decode(() => AiTasks.fromJson(_json(reply) as Json));
  }

  Stream<AiTaskEvent> followReaderAiTasks({
    String? reader,
    Completer<void>? cancellation,
    Duration? requestTimeout,
    int? lineLimit,
    int? limit,
  }) => api
      .lines(
        Operation.followReaderAiTasks,
        reader: reader,
        cancellation: cancellation,
        requestTimeout: requestTimeout,
        lineLimit: lineLimit,
        limit: limit,
      )
      .map((line) => _decode(() => AiTaskEvent.fromJson(_line(line) as Json)));

  Future<AiTask> readReaderAiTask({required String id, String? reader}) async {
    final reply = await api.call(
      Operation.readReaderAiTask,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => AiTask.fromJson(_json(reply) as Json));
  }

  Future<AiTask> cancelReaderAiTask({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.cancelReaderAiTask,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => AiTask.fromJson(_json(reply) as Json));
  }

  Future<AiTask> retryReaderAiTask({required String id, String? reader}) async {
    final reply = await api.call(
      Operation.retryReaderAiTask,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => AiTask.fromJson(_json(reply) as Json));
  }

  Future<AiModels> readerAiModels({String? reader}) async {
    final reply = await api.call(Operation.readerAiModels, reader: reader);
    return _decode(() => AiModels.fromJson(_json(reply) as Json));
  }

  Future<void> readyMeAi({required AiModelChoice body, String? reader}) async {
    await api.call(Operation.readyMeAi, body: body.toJson(), reader: reader);
  }

  Future<AiModelFavorites> readerAiModelFavorites({
    required AiModelFavorites body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerAiModelFavorites,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AiModelFavorites.fromJson(_json(reply) as Json));
  }

  Future<AiThreads> listReaderAiThreads({
    String? book,
    String? mode,
    String? q,
    String? archived,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.listReaderAiThreads,
      query: {'book': ?book, 'mode': ?mode, 'q': ?q, 'archived': ?archived},
      reader: reader,
    );
    return _decode(() => AiThreads.fromJson(_json(reply) as Json));
  }

  Future<AiThread> createReaderAiThread({
    required NewAiThread body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.createReaderAiThread,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AiThread.fromJson(_json(reply) as Json));
  }

  Future<AiThreadPage> readReaderAiThread({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readReaderAiThread,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => AiThreadPage.fromJson(_json(reply) as Json));
  }

  Future<AiThread> changeReaderAiThread({
    required String id,
    required AiThreadChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.changeReaderAiThread,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AiThread.fromJson(_json(reply) as Json));
  }

  Future<void> deleteReaderAiThread({
    required String id,
    String? reader,
  }) async {
    await api.call(
      Operation.deleteReaderAiThread,
      path: {'id': id},
      reader: reader,
    );
  }

  Future<AiSendResult> sendReaderAiMessage({
    required String id,
    required AiSend body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.sendReaderAiMessage,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AiSendResult.fromJson(_json(reply) as Json));
  }

  Future<AiThread> stopReaderAiThread({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.stopReaderAiThread,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => AiThread.fromJson(_json(reply) as Json));
  }

  Future<List<ModelReceipt>> readerModelUsage({String? reader}) async {
    final reply = await api.call(Operation.readerModelUsage, reader: reader);
    return _decode(
      () => [
        for (final e in _json(reply) as List) ModelReceipt.fromJson(e as Json),
      ],
    );
  }

  Future<ModelReceipt> readerModelReceipt({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerModelReceipt,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => ModelReceipt.fromJson(_json(reply) as Json));
  }

  Future<ModelReceipt> resolveModelReceipt({
    required String id,
    required ReceiptResolution body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.resolveModelReceipt,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ModelReceipt.fromJson(_json(reply) as Json));
  }

  Future<AiBookSpace> readerAiBookSpace({
    required String book,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerAiBookSpace,
      path: {'book': book},
      reader: reader,
    );
    return _decode(() => AiBookSpace.fromJson(_json(reply) as Json));
  }

  Future<void> forgetReaderAiBook({
    required String book,
    String? reader,
  }) async {
    await api.call(
      Operation.forgetReaderAiBook,
      path: {'book': book},
      reader: reader,
    );
  }

  Future<AiKnown> correctReaderAiKnown({
    required String id,
    required AiKnownChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.correctReaderAiKnown,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AiKnown.fromJson(_json(reply) as Json));
  }

  Future<void> forgetReaderAiKnown({required String id, String? reader}) async {
    await api.call(
      Operation.forgetReaderAiKnown,
      path: {'id': id},
      reader: reader,
    );
  }

  Future<ReaderPreferences> readerPreferences({String? reader}) async {
    final reply = await api.call(Operation.readerPreferences, reader: reader);
    return _decode(() => ReaderPreferences.fromJson(_json(reply) as Json));
  }

  Future<ReaderPreferences> readerChangePreferences({
    required ReaderPreferencesChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerChangePreferences,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ReaderPreferences.fromJson(_json(reply) as Json));
  }

  Future<ReadingStats> readingStats({String? zone, String? reader}) async {
    final reply = await api.call(
      Operation.readingStats,
      query: {'zone': ?zone},
      reader: reader,
    );
    return _decode(() => ReadingStats.fromJson(_json(reply) as Json));
  }

  Future<ReadingGoals> setReadingGoals({
    required GoalsChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.setReadingGoals,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ReadingGoals.fromJson(_json(reply) as Json));
  }

  Future<FinishDates> changeFinish({
    required FinishChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.changeFinish,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => FinishDates.fromJson(_json(reply) as Json));
  }

  Future<ReaderData> readerData({String? reader}) async {
    final reply = await api.call(Operation.readerData, reader: reader);
    return _decode(() => ReaderData.fromJson(_json(reply) as Json));
  }

  Future<AiReadLog> readerAiLog({String? reader}) async {
    final reply = await api.call(Operation.readerAiLog, reader: reader);
    return _decode(() => AiReadLog.fromJson(_json(reply) as Json));
  }

  Future<FeedbackItem> readerSendFeedback({
    required FeedbackInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerSendFeedback,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => FeedbackItem.fromJson(_json(reply) as Json));
  }

  Future<ReaderShelves> readerShelves({
    String? book,
    int? covers,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerShelves,
      query: {'book': ?book, 'covers': ?covers?.toString()},
      reader: reader,
    );
    return _decode(() => ReaderShelves.fromJson(_json(reply) as Json));
  }

  Future<ReaderShelf> createReaderShelf({
    required ShelfInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.createReaderShelf,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ReaderShelf.fromJson(_json(reply) as Json));
  }

  Future<ReaderShelf> readerShelfInfo({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerShelfInfo,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => ReaderShelf.fromJson(_json(reply) as Json));
  }

  Future<ReaderShelf> updateReaderShelf({
    required String id,
    required ShelfInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.updateReaderShelf,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ReaderShelf.fromJson(_json(reply) as Json));
  }

  Future<void> removeReaderShelf({required String id, String? reader}) async {
    await api.call(
      Operation.removeReaderShelf,
      path: {'id': id},
      reader: reader,
    );
  }

  Future<void> orderReaderShelves({
    required ShelfOrder body,
    String? reader,
  }) async {
    await api.call(
      Operation.orderReaderShelves,
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<ShelfPreview> previewReaderShelf({
    int? wpm,
    required ShelfRules body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.previewReaderShelf,
      query: {'wpm': ?wpm?.toString()},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ShelfPreview.fromJson(_json(reply) as Json));
  }

  Future<ReaderShelf> changeReaderShelfBooks({
    required String id,
    required ShelfBooksChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.changeReaderShelfBooks,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ReaderShelf.fromJson(_json(reply) as Json));
  }

  Future<void> orderReaderShelfBooks({
    required String id,
    required ShelfOrder body,
    String? reader,
  }) async {
    await api.call(
      Operation.orderReaderShelfBooks,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<AddedBooks> addedBooks({String? reader}) async {
    final reply = await api.call(Operation.addedBooks, reader: reader);
    return _decode(() => AddedBooks.fromJson(_json(reply) as Json));
  }

  Future<AddedBook> announceBook({
    required AddedBookInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.announceBook,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AddedBook.fromJson(_json(reply) as Json));
  }

  Future<AddedBook> addedBook({required String id, String? reader}) async {
    final reply = await api.call(
      Operation.addedBook,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => AddedBook.fromJson(_json(reply) as Json));
  }

  Future<void> removeAddedBook({required String id, String? reader}) async {
    await api.call(Operation.removeAddedBook, path: {'id': id}, reader: reader);
  }

  Future<AddedBook> sendBookPart({
    required String id,
    required int from,
    required Uint8List bytes,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.sendBookPart,
      path: {'id': id},
      query: {'from': from.toString()},
      archive: bytes,
      reader: reader,
    );
    return _decode(() => AddedBook.fromJson(_json(reply) as Json));
  }

  Future<AddedBook> shareAddedBook({
    required String id,
    required AddedBookAudienceInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.shareAddedBook,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AddedBook.fromJson(_json(reply) as Json));
  }

  Future<AddedBookDetails> addedBookDetails({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.addedBookDetails,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => AddedBookDetails.fromJson(_json(reply) as Json));
  }

  Future<AddedBookDetails> editAddedBookDetail({
    required String id,
    required String field,
    required AddedBookDetailInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.editAddedBookDetail,
      path: {'id': id, 'field': field},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AddedBookDetails.fromJson(_json(reply) as Json));
  }

  Future<AddedBookDetails> restoreAddedBookDetail({
    required String id,
    required String field,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.restoreAddedBookDetail,
      path: {'id': id, 'field': field},
      reader: reader,
    );
    return _decode(() => AddedBookDetails.fromJson(_json(reply) as Json));
  }

  Future<AddedBook> answerAddedBook({
    required String id,
    required AddedBookAnswer body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.answerAddedBook,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AddedBook.fromJson(_json(reply) as Json));
  }

  Future<AddedBook> undoAddedBook({required String id, String? reader}) async {
    final reply = await api.call(
      Operation.undoAddedBook,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => AddedBook.fromJson(_json(reply) as Json));
  }

  Future<AddedBookSearched> searchAddedBook({
    required String id,
    required AddedBookSearch body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.searchAddedBook,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AddedBookSearched.fromJson(_json(reply) as Json));
  }

  Future<AddedBook> lookUpAddedBook({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.lookUpAddedBook,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => AddedBook.fromJson(_json(reply) as Json));
  }

  Future<AddedBook> leaveAddedBookAsItIs({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.leaveAddedBookAsItIs,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => AddedBook.fromJson(_json(reply) as Json));
  }

  Future<SharedBook> sharedBook({required String id, String? reader}) async {
    final reply = await api.call(
      Operation.sharedBook,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => SharedBook.fromJson(_json(reply) as Json));
  }

  Future<void> removeSharedBook({required String id, String? reader}) async {
    await api.call(
      Operation.removeSharedBook,
      path: {'id': id},
      reader: reader,
    );
  }

  Future<ReaderFonts> readerFonts({String? reader}) async {
    final reply = await api.call(Operation.readerFonts, reader: reader);
    return _decode(() => ReaderFonts.fromJson(_json(reply) as Json));
  }

  Future<ReaderFont> addReaderFont({
    String? name_,
    required Uint8List bytes,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.addReaderFont,
      query: {'name': ?name_},
      fontFile: bytes,
      reader: reader,
    );
    return _decode(() => ReaderFont.fromJson(_json(reply) as Json));
  }

  Future<Reply> readerFontFile({required String id, String? reader}) async {
    return api.call(Operation.readerFontFile, path: {'id': id}, reader: reader);
  }

  Future<ReaderFonts> renameReaderFont({
    required String id,
    required FontRename body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.renameReaderFont,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ReaderFonts.fromJson(_json(reply) as Json));
  }

  Future<void> removeReaderFont({required String id, String? reader}) async {
    await api.call(
      Operation.removeReaderFont,
      path: {'id': id},
      reader: reader,
    );
  }

  Future<Reply> readerExport({String? ticket, String? reader}) async {
    return api.call(
      Operation.readerExport,
      query: {'ticket': ?ticket},
      reader: reader,
    );
  }

  Future<void> readerForgetBook({required String id, String? reader}) async {
    await api.call(
      Operation.readerForgetBook,
      path: {'id': id},
      reader: reader,
    );
  }

  Future<void> readerClearAskHistory({String? reader}) async {
    await api.call(Operation.readerClearAskHistory, reader: reader);
  }

  Future<ExportLink> readerExportLink({
    ExportOptions? body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerExportLink,
      body: body?.toJson(),
      reader: reader,
    );
    return _decode(() => ExportLink.fromJson(_json(reply) as Json));
  }

  Future<Inbox> readerInbox({String? reader}) async {
    final reply = await api.call(Operation.readerInbox, reader: reader);
    return _decode(() => Inbox.fromJson(_json(reply) as Json));
  }

  Future<void> readerInboxSeen({String? reader}) async {
    await api.call(Operation.readerInboxSeen, reader: reader);
  }

  Future<BookMarks> readerBookMarks({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerBookMarks,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => BookMarks.fromJson(_json(reply) as Json));
  }

  Future<BookMarks> readerMarkBook({
    required String id,
    required BookMarksChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerMarkBook,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => BookMarks.fromJson(_json(reply) as Json));
  }

  Future<void> readerChooseCover({
    required String id,
    required CoverChoice body,
    String? reader,
  }) async {
    await api.call(
      Operation.readerChooseCover,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<void> readerStartOver({required String id, String? reader}) async {
    await api.call(Operation.readerStartOver, path: {'id': id}, reader: reader);
  }

  Future<ReadingLists> readerReadingLists({
    String? book,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerReadingLists,
      query: {'book': ?book},
      reader: reader,
    );
    return _decode(() => ReadingLists.fromJson(_json(reply) as Json));
  }

  Future<ReadingListDetail> readerReadingList({
    required String list,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerReadingList,
      path: {'list': list},
      reader: reader,
    );
    return _decode(() => ReadingListDetail.fromJson(_json(reply) as Json));
  }

  Future<void> readerReorderUpNext({
    required UpNextOrder body,
    String? reader,
  }) async {
    await api.call(
      Operation.readerReorderUpNext,
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<ReadingLists> readerAddToList({
    required String id,
    required ReadingListAdd body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerAddToList,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ReadingLists.fromJson(_json(reply) as Json));
  }

  Future<ReadingLists> readerRemoveFromList({
    required String id,
    required String list,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerRemoveFromList,
      path: {'id': id, 'list': list},
      reader: reader,
    );
    return _decode(() => ReadingLists.fromJson(_json(reply) as Json));
  }

  Future<AiConnections> listAiConnections({String? reader}) async {
    final reply = await api.call(Operation.listAiConnections, reader: reader);
    return _decode(() => AiConnections.fromJson(_json(reply) as Json));
  }

  Future<VoiceAvailability> getVoiceAvailability({
    String? book,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getVoiceAvailability,
      query: {'book': ?book},
      reader: reader,
    );
    return _decode(() => VoiceAvailability.fromJson(_json(reply) as Json));
  }

  Future<AiDisconnected> disconnectAiProvider({
    required String provider,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.disconnectAiProvider,
      path: {'provider': provider},
      reader: reader,
    );
    return _decode(() => AiDisconnected.fromJson(_json(reply) as Json));
  }

  Future<ConsentTerms> getAiConsent({
    required String provider,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getAiConsent,
      path: {'provider': provider},
      reader: reader,
    );
    return _decode(() => ConsentTerms.fromJson(_json(reply) as Json));
  }

  Future<SpendConsent> allowAiProvider({
    required String provider,
    required ConsentChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.allowAiProvider,
      path: {'provider': provider},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => SpendConsent.fromJson(_json(reply) as Json));
  }

  Future<void> withdrawAiProvider({
    required String provider,
    String? reader,
  }) async {
    await api.call(
      Operation.withdrawAiProvider,
      path: {'provider': provider},
      reader: reader,
    );
  }

  Future<AiSignInStarted> beginAiSignIn({
    required String provider,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.beginAiSignIn,
      path: {'provider': provider},
      reader: reader,
    );
    return _decode(() => AiSignInStarted.fromJson(_json(reply) as Json));
  }

  Future<AiSignInProgress> aiSignInProgress({
    required String provider,
    required String flow,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.aiSignInProgress,
      path: {'provider': provider, 'flow': flow},
      reader: reader,
    );
    return _decode(() => AiSignInProgress.fromJson(_json(reply) as Json));
  }

  Future<AiAccount> completeAiSignIn({
    required String provider,
    required String flow,
    required AiCode body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.completeAiSignIn,
      path: {'provider': provider, 'flow': flow},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AiAccount.fromJson(_json(reply) as Json));
  }

  Future<void> cancelAiSignIn({
    required String provider,
    required String flow,
    String? reader,
  }) async {
    await api.call(
      Operation.cancelAiSignIn,
      path: {'provider': provider, 'flow': flow},
      reader: reader,
    );
  }

  Future<void> agreeToAiDisclosure({
    required String provider,
    required AiAgreement body,
    String? reader,
  }) async {
    await api.call(
      Operation.agreeToAiDisclosure,
      path: {'provider': provider},
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<void> answerAiQuestion({
    required String provider,
    required AiAnswer body,
    String? reader,
  }) async {
    await api.call(
      Operation.answerAiQuestion,
      path: {'provider': provider},
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<AiHandoff> startAiHandoff({
    required String provider,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.startAiHandoff,
      path: {'provider': provider},
      reader: reader,
    );
    return _decode(() => AiHandoff.fromJson(_json(reply) as Json));
  }

  Future<AiSignInStarted> redeemAiHandoff({
    required String provider,
    required AiHandoffRedeem body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.redeemAiHandoff,
      path: {'provider': provider},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AiSignInStarted.fromJson(_json(reply) as Json));
  }

  Future<CredentialList> listCredentials({String? reader}) async {
    final reply = await api.call(Operation.listCredentials, reader: reader);
    return _decode(() => CredentialList.fromJson(_json(reply) as Json));
  }

  Future<CredentialStatus> linkCredential({
    required String kind,
    required String provider,
    required CredentialInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.linkCredential,
      path: {'kind': kind, 'provider': provider},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => CredentialStatus.fromJson(_json(reply) as Json));
  }

  Future<void> removeCredential({
    required String handle,
    String? reader,
  }) async {
    await api.call(
      Operation.removeCredential,
      path: {'handle': handle},
      reader: reader,
    );
  }

  Future<LibraryAccounts> libraryAccounts({String? reader}) async {
    final reply = await api.call(Operation.libraryAccounts, reader: reader);
    return _decode(() => LibraryAccounts.fromJson(_json(reply) as Json));
  }

  Future<LibraryAccounts> linkLibraryAccount({
    required String id,
    required CredentialInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.linkLibraryAccount,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => LibraryAccounts.fromJson(_json(reply) as Json));
  }

  Future<LibraryAccounts> unlinkLibraryAccount({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.unlinkLibraryAccount,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => LibraryAccounts.fromJson(_json(reply) as Json));
  }

  Future<PushConfig> pushConfig({String? reader}) async {
    final reply = await api.call(Operation.pushConfig, reader: reader);
    return _decode(() => PushConfig.fromJson(_json(reply) as Json));
  }

  Future<ReadingAppList> readingAppsList({String? reader}) async {
    final reply = await api.call(Operation.readingAppsList, reader: reader);
    return _decode(() => ReadingAppList.fromJson(_json(reply) as Json));
  }

  Future<ReadingAppCreated> readingAppCreate({
    required ReadingAppInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readingAppCreate,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ReadingAppCreated.fromJson(_json(reply) as Json));
  }

  Future<void> readingAppRevoke({required String id, String? reader}) async {
    await api.call(
      Operation.readingAppRevoke,
      path: {'id': id},
      reader: reader,
    );
  }

  Future<AutomationList> automationsList({String? reader}) async {
    final reply = await api.call(Operation.automationsList, reader: reader);
    return _decode(() => AutomationList.fromJson(_json(reply) as Json));
  }

  Future<AutomationCreated> automationCreate({
    required AutomationInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.automationCreate,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AutomationCreated.fromJson(_json(reply) as Json));
  }

  Future<Automation> automationChange({
    required String id,
    required AutomationChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.automationChange,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => Automation.fromJson(_json(reply) as Json));
  }

  Future<void> automationDelete({required String id, String? reader}) async {
    await api.call(
      Operation.automationDelete,
      path: {'id': id},
      reader: reader,
    );
  }

  Future<AutomationDeliveries> automationDeliveries({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.automationDeliveries,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => AutomationDeliveries.fromJson(_json(reply) as Json));
  }

  Future<AutomationTestResult> automationTest({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.automationTest,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => AutomationTestResult.fromJson(_json(reply) as Json));
  }

  Future<Automation> automationRetry({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.automationRetry,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => Automation.fromJson(_json(reply) as Json));
  }

  Future<ApiKeyList> apiKeysList({String? reader}) async {
    final reply = await api.call(Operation.apiKeysList, reader: reader);
    return _decode(() => ApiKeyList.fromJson(_json(reply) as Json));
  }

  Future<ApiKeyCreated> apiKeyCreate({
    required ApiKeyInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.apiKeyCreate,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ApiKeyCreated.fromJson(_json(reply) as Json));
  }

  Future<void> apiKeyRevoke({required String id, String? reader}) async {
    await api.call(Operation.apiKeyRevoke, path: {'id': id}, reader: reader);
  }

  Future<AgentTokenList> agentTokensList({String? reader}) async {
    final reply = await api.call(Operation.agentTokensList, reader: reader);
    return _decode(() => AgentTokenList.fromJson(_json(reply) as Json));
  }

  Future<AgentTokenCreated> agentTokenCreate({
    required AgentTokenInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.agentTokenCreate,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AgentTokenCreated.fromJson(_json(reply) as Json));
  }

  Future<AgentToken> agentTokenChange({
    required String id,
    required AgentTokenChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.agentTokenChange,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AgentToken.fromJson(_json(reply) as Json));
  }

  Future<void> agentTokenRevoke({required String id, String? reader}) async {
    await api.call(
      Operation.agentTokenRevoke,
      path: {'id': id},
      reader: reader,
    );
  }

  Future<void> pushRegister({
    required String device,
    required PushDeviceInput body,
    String? reader,
  }) async {
    await api.call(
      Operation.pushRegister,
      path: {'device': device},
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<void> pushRemove({required String device, String? reader}) async {
    await api.call(
      Operation.pushRemove,
      path: {'device': device},
      reader: reader,
    );
  }

  Future<PushTestResult> pushTest({
    required String device,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.pushTest,
      path: {'device': device},
      reader: reader,
    );
    return _decode(() => PushTestResult.fromJson(_json(reply) as Json));
  }

  Future<ImportReport> postMeImport({
    required Uint8List bytes,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.postMeImport,
      archive: bytes,
      reader: reader,
    );
    return _decode(() => ImportReport.fromJson(_json(reply) as Json));
  }

  Future<ReaderPlugins> readerPluginsList({String? reader}) async {
    final reply = await api.call(Operation.readerPluginsList, reader: reader);
    return _decode(() => ReaderPlugins.fromJson(_json(reply) as Json));
  }

  Future<ReaderPlugin> readerPluginChoose({
    required String id,
    required ReaderPluginChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerPluginChoose,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ReaderPlugin.fromJson(_json(reply) as Json));
  }

  Future<Features> capabilities({int? displayMajor, String? reader}) async {
    final reply = await api.call(
      Operation.capabilities,
      query: {'displayMajor': ?displayMajor?.toString()},
      reader: reader,
    );
    return _decode(() => Features.fromJson(_json(reply) as Json));
  }

  Future<List<ProviderDescriptor>> listProviders({String? reader}) async {
    final reply = await api.call(Operation.listProviders, reader: reader);
    return _decode(
      () => [
        for (final e in _json(reply) as List)
          ProviderDescriptor.fromJson(e as Json),
      ],
    );
  }

  Future<EnrichmentProjection> readEditionEnrichments({
    required String edition,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readEditionEnrichments,
      path: {'edition': edition},
      reader: reader,
    );
    return _decode(() => EnrichmentProjection.fromJson(_json(reply) as Json));
  }

  Future<EnrichmentField> editEditionEnrichment({
    required String edition,
    required String field,
    required EnrichmentEditRequest body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.editEditionEnrichment,
      path: {'edition': edition, 'field': field},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => EnrichmentField.fromJson(_json(reply) as Json));
  }

  Future<SharedSnapshot> readWebSharedPlayback({
    required String edition,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readWebSharedPlayback,
      path: {'edition': edition},
      reader: reader,
    );
    return _decode(() => SharedSnapshot.fromJson(_json(reply) as Json));
  }

  Future<SharedSnapshot> startSharedPlayback({
    required String edition,
    required SharedStart body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.startSharedPlayback,
      path: {'edition': edition},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => SharedSnapshot.fromJson(_json(reply) as Json));
  }

  Future<void> stopSharedPlayback({
    required String edition,
    String? reader,
  }) async {
    await api.call(
      Operation.stopSharedPlayback,
      path: {'edition': edition},
      reader: reader,
    );
  }

  Future<SharedText> readWebSharedText({
    required String edition,
    required String href,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readWebSharedText,
      path: {'edition': edition},
      query: {'href': href},
      reader: reader,
    );
    return _decode(() => SharedText.fromJson(_json(reply) as Json));
  }

  Future<SharedReply> commandWebSharedPlayback({
    required String edition,
    required SharedCommand body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.commandWebSharedPlayback,
      path: {'edition': edition},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => SharedReply.fromJson(_json(reply) as Json));
  }

  Future<DisplayRevision> shareReadingWord({
    required String edition,
    required DisplayReadingInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.shareReadingWord,
      path: {'edition': edition},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => DisplayRevision.fromJson(_json(reply) as Json));
  }

  Future<DisplayRevision> updateDisplayWord({
    required String edition,
    required DisplayCommand body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.updateDisplayWord,
      path: {'edition': edition},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => DisplayRevision.fromJson(_json(reply) as Json));
  }

  Future<CheckpointRecoveryCode> exportCheckpointRecovery({
    required String edition,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.exportCheckpointRecovery,
      path: {'edition': edition},
      reader: reader,
    );
    return _decode(() => CheckpointRecoveryCode.fromJson(_json(reply) as Json));
  }

  Future<CheckpointRecoveryPreview> previewCheckpointRecovery({
    required String edition,
    required CheckpointRecoveryInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.previewCheckpointRecovery,
      path: {'edition': edition},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(
      () => CheckpointRecoveryPreview.fromJson(_json(reply) as Json),
    );
  }

  Future<Checkpoint> restoreCheckpointRecovery({
    required String edition,
    required CheckpointRecoveryInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.restoreCheckpointRecovery,
      path: {'edition': edition},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => Checkpoint.fromJson(_json(reply) as Json));
  }

  Future<PublicationMetadata> getPublicationMetadata({
    required String edition,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getPublicationMetadata,
      path: {'edition': edition},
      reader: reader,
    );
    return _decode(() => PublicationMetadata.fromJson(_json(reply) as Json));
  }

  Future<PublicationMetadataExport> exportPublicationMetadata({
    required String edition,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.exportPublicationMetadata,
      path: {'edition': edition},
      reader: reader,
    );
    return _decode(
      () => PublicationMetadataExport.fromJson(_json(reply) as Json),
    );
  }

  Future<List<StudyNoteRevision>> studyNoteHistory({
    required String edition,
    required String note,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.studyNoteHistory,
      path: {'edition': edition, 'note': note},
      reader: reader,
    );
    return _decode(
      () => [
        for (final e in _json(reply) as List)
          StudyNoteRevision.fromJson(e as Json),
      ],
    );
  }

  Future<StudyNote> changeStudyNote({
    required String edition,
    required String note,
    required StudyNoteChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.changeStudyNote,
      path: {'edition': edition, 'note': note},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => StudyNote.fromJson(_json(reply) as Json));
  }

  Future<Reply> downloadStudyNoteMarkdown({
    required String edition,
    required String note,
    String? reader,
  }) async {
    return api.call(
      Operation.downloadStudyNoteMarkdown,
      path: {'edition': edition, 'note': note},
      reader: reader,
    );
  }

  Future<List<StudyNote>> listStudyNotes({
    required String edition,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.listStudyNotes,
      path: {'edition': edition},
      reader: reader,
    );
    return _decode(
      () => [
        for (final e in _json(reply) as List) StudyNote.fromJson(e as Json),
      ],
    );
  }

  Future<StudyNote> saveStudyNote({
    required String edition,
    required StudyNoteInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.saveStudyNote,
      path: {'edition': edition},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => StudyNote.fromJson(_json(reply) as Json));
  }

  Future<StudyJobStatus> latestStudyJob({
    required String edition,
    required String href,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.latestStudyJob,
      path: {'edition': edition},
      query: {'href': href},
      reader: reader,
    );
    return _decode(() => StudyJobStatus.fromJson(_json(reply) as Json));
  }

  Future<StudyJobStatus> readStudyJob({
    required String edition,
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readStudyJob,
      path: {'edition': edition, 'id': id},
      reader: reader,
    );
    return _decode(() => StudyJobStatus.fromJson(_json(reply) as Json));
  }

  Future<StudyJobStatus> cancelStudyJob({
    required String edition,
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.cancelStudyJob,
      path: {'edition': edition, 'id': id},
      reader: reader,
    );
    return _decode(() => StudyJobStatus.fromJson(_json(reply) as Json));
  }

  Future<ReadingEvidence> readEvidence({
    required String edition,
    required String href,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readEvidence,
      path: {'edition': edition},
      query: {'href': href},
      reader: reader,
    );
    return _decode(() => ReadingEvidence.fromJson(_json(reply) as Json));
  }

  Future<ReadingAck> acknowledgeReading({
    required String edition,
    required ReadingBatch body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.acknowledgeReading,
      path: {'edition': edition},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ReadingAck.fromJson(_json(reply) as Json));
  }

  Future<ReadingWriter> startReadingWriter({
    required String edition,
    required ReadingWriterInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.startReadingWriter,
      path: {'edition': edition},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ReadingWriter.fromJson(_json(reply) as Json));
  }

  Future<void> releaseReadingWriter({
    required String edition,
    required String epoch,
    String? reader,
  }) async {
    await api.call(
      Operation.releaseReadingWriter,
      path: {'edition': edition, 'epoch': epoch},
      reader: reader,
    );
  }

  Future<Checkpoint> getCheckpoint({
    required String edition,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getCheckpoint,
      path: {'edition': edition},
      reader: reader,
    );
    return _decode(() => Checkpoint.fromJson(_json(reply) as Json));
  }

  Future<Checkpoint> saveCheckpoint({
    required String edition,
    required CheckpointRequest body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.saveCheckpoint,
      path: {'edition': edition},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => Checkpoint.fromJson(_json(reply) as Json));
  }

  Future<ReadingManifest> readingManifest({
    required String edition,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readingManifest,
      path: {'edition': edition},
      reader: reader,
    );
    return _decode(() => ReadingManifest.fromJson(_json(reply) as Json));
  }

  Future<ExportLink> originalLink({
    required String edition,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.originalLink,
      path: {'edition': edition},
      reader: reader,
    );
    return _decode(() => ExportLink.fromJson(_json(reply) as Json));
  }

  Future<PdfLayout> readerPdfLayout({
    required String edition,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerPdfLayout,
      path: {'edition': edition},
      reader: reader,
    );
    return _decode(() => PdfLayout.fromJson(_json(reply) as Json));
  }

  Future<Reply> readerPdfPage({
    required String edition,
    required String page,
    required int width,
    String? reader,
  }) async {
    return api.call(
      Operation.readerPdfPage,
      path: {'edition': edition, 'page': page},
      query: {'width': width.toString()},
      reader: reader,
    );
  }

  Future<PdfWords> readerPdfWords({
    required String edition,
    required String page,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerPdfWords,
      path: {'edition': edition, 'page': page},
      reader: reader,
    );
    return _decode(() => PdfWords.fromJson(_json(reply) as Json));
  }

  Future<Reply> getOriginalEpub({
    required String edition,
    String? ticket,
    String? reader,
  }) async {
    return api.call(
      Operation.getOriginalEpub,
      path: {'edition': edition},
      query: {'ticket': ?ticket},
      reader: reader,
    );
  }

  Future<TextBlock> readBlock({
    required String edition,
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readBlock,
      path: {'edition': edition, 'id': id},
      reader: reader,
    );
    return _decode(() => TextBlock.fromJson(_json(reply) as Json));
  }

  Future<ChapterMarkup> readerChapterMarkup({
    required String edition,
    required String href,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerChapterMarkup,
      path: {'edition': edition},
      query: {'href': href},
      reader: reader,
    );
    return _decode(() => ChapterMarkup.fromJson(_json(reply) as Json));
  }

  Future<Reply> readerBookImage({
    required String edition,
    required String path,
    int? width,
    String? reader,
  }) async {
    return api.call(
      Operation.readerBookImage,
      path: {'edition': edition},
      query: {'path': path, 'width': ?width?.toString()},
      reader: reader,
    );
  }

  Future<ReadingReach> getEditionsEditionReadRangesReach({
    required String edition,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getEditionsEditionReadRangesReach,
      path: {'edition': edition},
      reader: reader,
    );
    return _decode(() => ReadingReach.fromJson(_json(reply) as Json));
  }

  Future<CompletedChapters> getCompletedChapters({
    required String edition,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getCompletedChapters,
      path: {'edition': edition},
      reader: reader,
    );
    return _decode(() => CompletedChapters.fromJson(_json(reply) as Json));
  }

  Future<CompletedChapters> completeChapter({
    required String edition,
    required ChapterCompleteInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.completeChapter,
      path: {'edition': edition},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => CompletedChapters.fromJson(_json(reply) as Json));
  }

  Future<MetadataBatchStatus> createMetadataBatch({
    required CreateMetadataBatchRequest body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.createMetadataBatch,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => MetadataBatchStatus.fromJson(_json(reply) as Json));
  }

  Future<MetadataBatchList> getMetadataBatches({String? reader}) async {
    final reply = await api.call(Operation.getMetadataBatches, reader: reader);
    return _decode(() => MetadataBatchList.fromJson(_json(reply) as Json));
  }

  Future<MetadataBatchStatus> getMetadataBatch({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getMetadataBatch,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => MetadataBatchStatus.fromJson(_json(reply) as Json));
  }

  Future<MetadataJobSummary> getMetadataJob({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getMetadataJob,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => MetadataJobSummary.fromJson(_json(reply) as Json));
  }

  Future<MetadataJobSummary> cancelMetadataJob({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.cancelMetadataJob,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => MetadataJobSummary.fromJson(_json(reply) as Json));
  }

  Future<MetadataJobSummary> retryMetadataJob({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.retryMetadataJob,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => MetadataJobSummary.fromJson(_json(reply) as Json));
  }

  Future<List<MetadataScheduleView>> listMetadataSchedules({
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.listMetadataSchedules,
      reader: reader,
    );
    return _decode(
      () => [
        for (final e in _json(reply) as List)
          MetadataScheduleView.fromJson(e as Json),
      ],
    );
  }

  Future<MetadataScheduleView> createMetadataSchedule({
    required CreateMetadataScheduleRequest body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.createMetadataSchedule,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => MetadataScheduleView.fromJson(_json(reply) as Json));
  }

  Future<MetadataScheduleView> getMetadataSchedule({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getMetadataSchedule,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => MetadataScheduleView.fromJson(_json(reply) as Json));
  }

  Future<MetadataScheduleView> updateMetadataSchedule({
    required String id,
    required UpdateMetadataScheduleRequest body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.updateMetadataSchedule,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => MetadataScheduleView.fromJson(_json(reply) as Json));
  }

  Future<DeletedScheduleView> deleteMetadataSchedule({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.deleteMetadataSchedule,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => DeletedScheduleView.fromJson(_json(reply) as Json));
  }

  Future<Reply> exportMetadataBundle({
    required MetadataExportRequest body,
    String? reader,
  }) async {
    return api.call(
      Operation.exportMetadataBundle,
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<MetadataImportSummary> importMetadataBundle({
    String? audience,
    String? dryRun,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.importMetadataBundle,
      query: {'audience': ?audience, 'dryRun': ?dryRun},
      reader: reader,
    );
    return _decode(() => MetadataImportSummary.fromJson(_json(reply) as Json));
  }

  Future<AccountRecoveryCode> choosePassword({
    required NewPasswordRequest body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.choosePassword,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AccountRecoveryCode.fromJson(_json(reply) as Json));
  }

  Future<ReaderInvitation> inviteAccount({
    required AccountInvitationRequest body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.inviteAccount,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ReaderInvitation.fromJson(_json(reply) as Json));
  }

  Future<AccountRecoveryCode> enrollAccount({
    required AccountEnrollment body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.enrollAccount,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AccountRecoveryCode.fromJson(_json(reply) as Json));
  }

  Future<AccountRecoveryCode> finishAccount({
    required AccountFinish body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.finishAccount,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AccountRecoveryCode.fromJson(_json(reply) as Json));
  }

  Future<Reader> signInWordPerch({
    required AccountLogin body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.signInWordPerch,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => Reader.fromJson(_json(reply) as Json));
  }

  Future<AccountRecoveryCode> recoverAccount({
    required AccountRecovery body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.recoverAccount,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AccountRecoveryCode.fromJson(_json(reply) as Json));
  }

  Future<void> signOutEverywhere({String? reader}) async {
    await api.call(Operation.signOutEverywhere, reader: reader);
  }

  Future<PasskeyChallenge> beginPasskeyRegistration({
    required PasskeyPassword body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.beginPasskeyRegistration,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => PasskeyChallenge.fromJson(_json(reply) as Json));
  }

  Future<void> savePasskey({
    required PasskeyFinish body,
    String? reader,
  }) async {
    await api.call(Operation.savePasskey, body: body.toJson(), reader: reader);
  }

  Future<PasskeyChallenge> beginPasskeySignIn({String? reader}) async {
    final reply = await api.call(Operation.beginPasskeySignIn, reader: reader);
    return _decode(() => PasskeyChallenge.fromJson(_json(reply) as Json));
  }

  Future<Reader> signInWithPasskey({
    required PasskeyFinish body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.signInWithPasskey,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => Reader.fromJson(_json(reply) as Json));
  }

  Future<void> clearPasskeys({
    required PasskeyPassword body,
    String? reader,
  }) async {
    await api.call(
      Operation.clearPasskeys,
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<void> signOut({String? reader}) async {
    await api.call(Operation.signOut, reader: reader);
  }

  Future<SignInMethods> signInMethods({String? reader}) async {
    final reply = await api.call(Operation.signInMethods, reader: reader);
    return _decode(() => SignInMethods.fromJson(_json(reply) as Json));
  }

  Future<void> startOidcSignIn({String? intent, String? reader}) async {
    await api.call(
      Operation.startOidcSignIn,
      query: {'intent': ?intent},
      reader: reader,
    );
  }

  Future<void> finishOidcSignIn({
    String? state,
    String? code,
    String? error,
    String? reader,
  }) async {
    await api.call(
      Operation.finishOidcSignIn,
      query: {'state': ?state, 'code': ?code, 'error': ?error},
      reader: reader,
    );
  }

  Future<void> receiveOidcBackChannelLogout({
    required Uint8List bytes,
    String? reader,
  }) async {
    await api.call(
      Operation.receiveOidcBackChannelLogout,
      archive: bytes,
      reader: reader,
    );
  }

  Future<DisplayCode> requestDisplayPairing({
    required DisplayRequest body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.requestDisplayPairing,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => DisplayCode.fromJson(_json(reply) as Json));
  }

  Future<DisplayCandidate> reviewDisplayPairing({
    required DisplayApproval body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.reviewDisplayPairing,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => DisplayCandidate.fromJson(_json(reply) as Json));
  }

  Future<void> approveDisplayPairing({
    required String id,
    required DisplayApproval body,
    String? reader,
  }) async {
    await api.call(
      Operation.approveDisplayPairing,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<void> cancelDisplayPairing({
    required String id,
    required DisplayExchange body,
    String? reader,
  }) async {
    await api.call(
      Operation.cancelDisplayPairing,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<DisplayDevice> exchangeDisplayPairing({
    required String id,
    required DisplayExchange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.exchangeDisplayPairing,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => DisplayDevice.fromJson(_json(reply) as Json));
  }

  Future<DisplayTurn> takeDisplayTurn({String? reader}) async {
    final reply = await api.call(Operation.takeDisplayTurn, reader: reader);
    return _decode(() => DisplayTurn.fromJson(_json(reply) as Json));
  }

  Future<void> leaveDisplayTurn({String? reader}) async {
    await api.call(Operation.leaveDisplayTurn, reader: reader);
  }

  Future<void> answerDisplayTurn({
    required String id,
    required DisplayTurnAnswer body,
    String? reader,
  }) async {
    await api.call(
      Operation.answerDisplayTurn,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<void> setDisplayAskFirst({
    required String id,
    required DisplayAskFirst body,
    String? reader,
  }) async {
    await api.call(
      Operation.setDisplayAskFirst,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<void> setDisplayAi({
    required String id,
    required DisplayAi body,
    String? reader,
  }) async {
    await api.call(
      Operation.setDisplayAi,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<AgentOffer> askForAgentAccess({
    required AgentAsk body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.askForAgentAccess,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AgentOffer.fromJson(_json(reply) as Json));
  }

  Future<ApiKeyCreated> exchangeAgentAccess({
    required String id,
    required AgentExchange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.exchangeAgentAccess,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ApiKeyCreated.fromJson(_json(reply) as Json));
  }

  Future<AgentRequest> reviewAgentAccess({
    required AgentCode body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.reviewAgentAccess,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AgentRequest.fromJson(_json(reply) as Json));
  }

  Future<void> approveAgentAccess({
    required String id,
    required AgentApproval body,
    String? reader,
  }) async {
    await api.call(
      Operation.approveAgentAccess,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<void> refuseAgentAccess({
    required String id,
    required AgentCode body,
    String? reader,
  }) async {
    await api.call(
      Operation.refuseAgentAccess,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<SharedSnapshot> readTvSharedPlayback({String? reader}) async {
    final reply = await api.call(
      Operation.readTvSharedPlayback,
      reader: reader,
    );
    return _decode(() => SharedSnapshot.fromJson(_json(reply) as Json));
  }

  Future<SharedText> readTvSharedText({
    required String href,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readTvSharedText,
      query: {'href': href},
      reader: reader,
    );
    return _decode(() => SharedText.fromJson(_json(reply) as Json));
  }

  Future<SharedReply> commandTvSharedPlayback({
    required SharedCommand body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.commandTvSharedPlayback,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => SharedReply.fromJson(_json(reply) as Json));
  }

  Future<DisplayReading> displayReading({String? reader}) async {
    final reply = await api.call(Operation.displayReading, reader: reader);
    return _decode(() => DisplayReading.fromJson(_json(reply) as Json));
  }

  Future<DisplayDevice> currentDisplay({String? reader}) async {
    final reply = await api.call(Operation.currentDisplay, reader: reader);
    return _decode(() => DisplayDevice.fromJson(_json(reply) as Json));
  }

  Future<void> disconnectDisplay({String? reader}) async {
    await api.call(Operation.disconnectDisplay, reader: reader);
  }

  Future<Home> displayHome({
    String? query,
    int? wpm,
    int? utcOffset,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayHome,
      query: {
        'query': ?query,
        'wpm': ?wpm?.toString(),
        'utcOffset': ?utcOffset?.toString(),
      },
      reader: reader,
    );
    return _decode(() => Home.fromJson(_json(reply) as Json));
  }

  Future<BookDetail> displayBookDetail({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayBookDetail,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => BookDetail.fromJson(_json(reply) as Json));
  }

  Future<ShelfBook> displayBook({required String id, String? reader}) async {
    final reply = await api.call(
      Operation.displayBook,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => ShelfBook.fromJson(_json(reply) as Json));
  }

  Future<Shelf> displayShelf({
    String? query,
    String? cursor,
    String? author,
    String? series,
    String? status,
    String? sort,
    String? shelf,
    int? wpm,
    String? genre,
    int? minMinutes,
    int? maxMinutes,
    String? letters,
    int? at,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayShelf,
      query: {
        'query': ?query,
        'cursor': ?cursor,
        'author': ?author,
        'series': ?series,
        'status': ?status,
        'sort': ?sort,
        'shelf': ?shelf,
        'wpm': ?wpm?.toString(),
        'genre': ?genre,
        'minMinutes': ?minMinutes?.toString(),
        'maxMinutes': ?maxMinutes?.toString(),
        'letters': ?letters,
        'at': ?at?.toString(),
      },
      reader: reader,
    );
    return _decode(() => Shelf.fromJson(_json(reply) as Json));
  }

  Future<Genres> displayGenres({int? covers, String? reader}) async {
    final reply = await api.call(
      Operation.displayGenres,
      query: {'covers': ?covers?.toString()},
      reader: reader,
    );
    return _decode(() => Genres.fromJson(_json(reply) as Json));
  }

  Future<Authors> displayAuthors({int? covers, String? reader}) async {
    final reply = await api.call(
      Operation.displayAuthors,
      query: {'covers': ?covers?.toString()},
      reader: reader,
    );
    return _decode(() => Authors.fromJson(_json(reply) as Json));
  }

  Future<SeriesGroups> displaySeries({int? covers, String? reader}) async {
    final reply = await api.call(
      Operation.displaySeries,
      query: {'covers': ?covers?.toString()},
      reader: reader,
    );
    return _decode(() => SeriesGroups.fromJson(_json(reply) as Json));
  }

  Future<ServerJobs> displayJobs({String? reader}) async {
    final reply = await api.call(Operation.displayJobs, reader: reader);
    return _decode(() => ServerJobs.fromJson(_json(reply) as Json));
  }

  Future<SeriesDetail> displaySeriesDetail({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displaySeriesDetail,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => SeriesDetail.fromJson(_json(reply) as Json));
  }

  Future<AuthorDetail> displayAuthorDetail({
    required String id,
    String? language,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayAuthorDetail,
      path: {'id': id},
      query: {'language': ?language},
      reader: reader,
    );
    return _decode(() => AuthorDetail.fromJson(_json(reply) as Json));
  }

  Future<SearchResults> displaySearch({
    String? query,
    int? covers,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displaySearch,
      query: {'query': ?query, 'covers': ?covers?.toString()},
      reader: reader,
    );
    return _decode(() => SearchResults.fromJson(_json(reply) as Json));
  }

  Future<Reply> displayAuthorPortrait({
    required String id,
    String? size,
    String? v,
    String? reader,
  }) async {
    return api.call(
      Operation.displayAuthorPortrait,
      path: {'id': id},
      query: {'size': ?size, 'v': ?v},
      reader: reader,
    );
  }

  Future<ReaderBookmarks> displayBookmarks({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayBookmarks,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => ReaderBookmarks.fromJson(_json(reply) as Json));
  }

  Future<ReaderBookmark> displayAddBookmark({
    required String id,
    required ReaderBookmarkInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayAddBookmark,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ReaderBookmark.fromJson(_json(reply) as Json));
  }

  Future<void> displayDeleteBookmark({
    required String bookmark,
    String? reader,
  }) async {
    await api.call(
      Operation.displayDeleteBookmark,
      path: {'bookmark': bookmark},
      reader: reader,
    );
  }

  Future<RecapScopes> displayRecapScopes({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayRecapScopes,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => RecapScopes.fromJson(_json(reply) as Json));
  }

  Future<PreparedStudy> displayStudyPrepare({
    required String id,
    required StudyRequest body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayStudyPrepare,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => PreparedStudy.fromJson(_json(reply) as Json));
  }

  Future<SavedParagraph> displaySaveParagraph({
    required String id,
    required StudySave body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displaySaveParagraph,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => SavedParagraph.fromJson(_json(reply) as Json));
  }

  Future<StudyPage> displayStudyRestore({
    required String id,
    required StudyRun body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayStudyRestore,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => StudyPage.fromJson(_json(reply) as Json));
  }

  Stream<StudyPage> displayStudyRun({
    required String id,
    required StudyRun body,
    String? reader,
    Completer<void>? cancellation,
    Duration? requestTimeout,
    int? lineLimit,
    int? limit,
  }) => api
      .lines(
        Operation.displayStudyRun,
        path: {'id': id},
        body: body.toJson(),
        reader: reader,
        cancellation: cancellation,
        requestTimeout: requestTimeout,
        lineLimit: lineLimit,
        limit: limit,
      )
      .map((line) => _decode(() => StudyPage.fromJson(_line(line) as Json)));

  Future<StudyOperation> displayStudyStatus({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayStudyStatus,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => StudyOperation.fromJson(_json(reply) as Json));
  }

  Future<StudyOperation> displayStudyCancel({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayStudyCancel,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => StudyOperation.fromJson(_json(reply) as Json));
  }

  Future<NotebookHome> displayNotebookHome({String? reader}) async {
    final reply = await api.call(Operation.displayNotebookHome, reader: reader);
    return _decode(() => NotebookHome.fromJson(_json(reply) as Json));
  }

  Future<BookJournal> displayBookJournal({
    required String book,
    String? before,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayBookJournal,
      path: {'book': book},
      query: {'before': ?before},
      reader: reader,
    );
    return _decode(() => BookJournal.fromJson(_json(reply) as Json));
  }

  Future<NotePage> displayNotePage({
    required String page,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayNotePage,
      path: {'page': page},
      reader: reader,
    );
    return _decode(() => NotePage.fromJson(_json(reply) as Json));
  }

  Future<NotePageHistory> displayNotePageHistory({
    required String page,
    int? before,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayNotePageHistory,
      path: {'page': page},
      query: {'before': ?before?.toString()},
      reader: reader,
    );
    return _decode(() => NotePageHistory.fromJson(_json(reply) as Json));
  }

  Future<NotePageUndone> displayUndoNotePageChange({
    required String page,
    required String change,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayUndoNotePageChange,
      path: {'page': page, 'change': change},
      reader: reader,
    );
    return _decode(() => NotePageUndone.fromJson(_json(reply) as Json));
  }

  Future<SpeechSpeakers> displaySpeech({String? reader}) async {
    final reply = await api.call(Operation.displaySpeech, reader: reader);
    return _decode(() => SpeechSpeakers.fromJson(_json(reply) as Json));
  }

  Future<SpeechVoices> displaySpeechVoices({
    required String speaker,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displaySpeechVoices,
      path: {'speaker': speaker},
      reader: reader,
    );
    return _decode(() => SpeechVoices.fromJson(_json(reply) as Json));
  }

  Future<Reply> displayReadSpeech({
    required String speaker,
    required SpeechPassage body,
    String? reader,
  }) async {
    return api.call(
      Operation.displayReadSpeech,
      path: {'speaker': speaker},
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<Reply> displayReadSpeechWithTimes({
    required String speaker,
    required SpeechPassage body,
    String? reader,
  }) async {
    return api.call(
      Operation.displayReadSpeechWithTimes,
      path: {'speaker': speaker},
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<HighlightPage> displayHighlights({
    String? q,
    String? book,
    String? tag,
    int? from,
    int? to,
    String? cursor,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayHighlights,
      query: {
        'q': ?q,
        'book': ?book,
        'tag': ?tag,
        'from': ?from?.toString(),
        'to': ?to?.toString(),
        'cursor': ?cursor,
      },
      reader: reader,
    );
    return _decode(() => HighlightPage.fromJson(_json(reply) as Json));
  }

  Future<BookCatchUp> displayCatchUp({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayCatchUp,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => BookCatchUp.fromJson(_json(reply) as Json));
  }

  Stream<BookCatchUp> displayAskCatchUp({
    required String id,
    required CatchUpAsk body,
    String? reader,
    Completer<void>? cancellation,
    Duration? requestTimeout,
    int? lineLimit,
    int? limit,
  }) => api
      .lines(
        Operation.displayAskCatchUp,
        path: {'id': id},
        body: body.toJson(),
        reader: reader,
        cancellation: cancellation,
        requestTimeout: requestTimeout,
        lineLimit: lineLimit,
        limit: limit,
      )
      .map((line) => _decode(() => BookCatchUp.fromJson(_line(line) as Json)));

  Stream<StudyPage> displayStudy({
    required String id,
    required StudyRequest body,
    String? reader,
    Completer<void>? cancellation,
    Duration? requestTimeout,
    int? lineLimit,
    int? limit,
  }) => api
      .lines(
        Operation.displayStudy,
        path: {'id': id},
        body: body.toJson(),
        reader: reader,
        cancellation: cancellation,
        requestTimeout: requestTimeout,
        lineLimit: lineLimit,
        limit: limit,
      )
      .map((line) => _decode(() => StudyPage.fromJson(_line(line) as Json)));

  Future<CardReview> displayGradeCard({
    required CardGrade body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayGradeCard,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => CardReview.fromJson(_json(reply) as Json));
  }

  Future<NotebookPage> displayNotebook({
    int? before,
    String? afterId,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayNotebook,
      query: {'before': ?before?.toString(), 'afterId': ?afterId},
      reader: reader,
    );
    return _decode(() => NotebookPage.fromJson(_json(reply) as Json));
  }

  Future<AskAnswer> displayAsk({
    required String id,
    required AskRequest body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayAsk,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AskAnswer.fromJson(_json(reply) as Json));
  }

  Future<IntelligenceState> displayIntelligence({
    String? book,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayIntelligence,
      query: {'book': ?book},
      reader: reader,
    );
    return _decode(() => IntelligenceState.fromJson(_json(reply) as Json));
  }

  Future<AiTasks> listDisplayAiTasks({String? reader}) async {
    final reply = await api.call(Operation.listDisplayAiTasks, reader: reader);
    return _decode(() => AiTasks.fromJson(_json(reply) as Json));
  }

  Stream<AiTaskEvent> followDisplayAiTasks({
    String? reader,
    Completer<void>? cancellation,
    Duration? requestTimeout,
    int? lineLimit,
    int? limit,
  }) => api
      .lines(
        Operation.followDisplayAiTasks,
        reader: reader,
        cancellation: cancellation,
        requestTimeout: requestTimeout,
        lineLimit: lineLimit,
        limit: limit,
      )
      .map((line) => _decode(() => AiTaskEvent.fromJson(_line(line) as Json)));

  Future<AiTask> readDisplayAiTask({required String id, String? reader}) async {
    final reply = await api.call(
      Operation.readDisplayAiTask,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => AiTask.fromJson(_json(reply) as Json));
  }

  Future<AiTask> cancelDisplayAiTask({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.cancelDisplayAiTask,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => AiTask.fromJson(_json(reply) as Json));
  }

  Future<AiModels> displayAiModels({String? reader}) async {
    final reply = await api.call(Operation.displayAiModels, reader: reader);
    return _decode(() => AiModels.fromJson(_json(reply) as Json));
  }

  Future<AiModelFavorites> displayAiModelFavorites({
    required AiModelFavorites body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayAiModelFavorites,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AiModelFavorites.fromJson(_json(reply) as Json));
  }

  Future<AiThreads> listDisplayAiThreads({
    String? book,
    String? mode,
    String? q,
    String? archived,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.listDisplayAiThreads,
      query: {'book': ?book, 'mode': ?mode, 'q': ?q, 'archived': ?archived},
      reader: reader,
    );
    return _decode(() => AiThreads.fromJson(_json(reply) as Json));
  }

  Future<AiThread> createDisplayAiThread({
    required NewAiThread body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.createDisplayAiThread,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AiThread.fromJson(_json(reply) as Json));
  }

  Future<AiThreadPage> readDisplayAiThread({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readDisplayAiThread,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => AiThreadPage.fromJson(_json(reply) as Json));
  }

  Future<AiThread> changeDisplayAiThread({
    required String id,
    required AiThreadChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.changeDisplayAiThread,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AiThread.fromJson(_json(reply) as Json));
  }

  Future<void> deleteDisplayAiThread({
    required String id,
    String? reader,
  }) async {
    await api.call(
      Operation.deleteDisplayAiThread,
      path: {'id': id},
      reader: reader,
    );
  }

  Future<AiSendResult> sendDisplayAiMessage({
    required String id,
    required AiSend body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.sendDisplayAiMessage,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AiSendResult.fromJson(_json(reply) as Json));
  }

  Future<AiThread> stopDisplayAiThread({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.stopDisplayAiThread,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => AiThread.fromJson(_json(reply) as Json));
  }

  Future<ReaderPreferences> displayPreferences({String? reader}) async {
    final reply = await api.call(Operation.displayPreferences, reader: reader);
    return _decode(() => ReaderPreferences.fromJson(_json(reply) as Json));
  }

  Future<ReaderPreferences> displayChangePreferences({
    required ReaderPreferencesChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayChangePreferences,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ReaderPreferences.fromJson(_json(reply) as Json));
  }

  Future<ReaderShelves> displayReaderShelves({
    String? book,
    int? covers,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayReaderShelves,
      query: {'book': ?book, 'covers': ?covers?.toString()},
      reader: reader,
    );
    return _decode(() => ReaderShelves.fromJson(_json(reply) as Json));
  }

  Future<ReaderShelf> displayReaderShelfInfo({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayReaderShelfInfo,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => ReaderShelf.fromJson(_json(reply) as Json));
  }

  Future<ReaderShelf> displayChangeShelfBooks({
    required String id,
    required ShelfBooksChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayChangeShelfBooks,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ReaderShelf.fromJson(_json(reply) as Json));
  }

  Future<ReaderFonts> displayReaderFonts({String? reader}) async {
    final reply = await api.call(Operation.displayReaderFonts, reader: reader);
    return _decode(() => ReaderFonts.fromJson(_json(reply) as Json));
  }

  Future<Reply> displayReaderFontFile({
    required String id,
    String? reader,
  }) async {
    return api.call(
      Operation.displayReaderFontFile,
      path: {'id': id},
      reader: reader,
    );
  }

  Future<ReadingStats> displayReadingStats({
    String? zone,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayReadingStats,
      query: {'zone': ?zone},
      reader: reader,
    );
    return _decode(() => ReadingStats.fromJson(_json(reply) as Json));
  }

  Future<ReaderData> displayData({String? reader}) async {
    final reply = await api.call(Operation.displayData, reader: reader);
    return _decode(() => ReaderData.fromJson(_json(reply) as Json));
  }

  Future<AiReadLog> displayAiLog({String? reader}) async {
    final reply = await api.call(Operation.displayAiLog, reader: reader);
    return _decode(() => AiReadLog.fromJson(_json(reply) as Json));
  }

  Future<FeedbackItem> displaySendFeedback({
    required FeedbackInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displaySendFeedback,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => FeedbackItem.fromJson(_json(reply) as Json));
  }

  Future<Inbox> displayInbox({String? reader}) async {
    final reply = await api.call(Operation.displayInbox, reader: reader);
    return _decode(() => Inbox.fromJson(_json(reply) as Json));
  }

  Future<void> displayInboxSeen({String? reader}) async {
    await api.call(Operation.displayInboxSeen, reader: reader);
  }

  Future<BookMarks> displayBookMarks({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayBookMarks,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => BookMarks.fromJson(_json(reply) as Json));
  }

  Future<BookMarks> displayMarkBook({
    required String id,
    required BookMarksChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayMarkBook,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => BookMarks.fromJson(_json(reply) as Json));
  }

  Future<void> displayStartOver({required String id, String? reader}) async {
    await api.call(
      Operation.displayStartOver,
      path: {'id': id},
      reader: reader,
    );
  }

  Future<MusicSources> displayMusic({String? reader}) async {
    final reply = await api.call(Operation.displayMusic, reader: reader);
    return _decode(() => MusicSources.fromJson(_json(reply) as Json));
  }

  Future<MusicPage> displayMusicItems({
    required String source,
    required String view,
    String? q,
    String? inside,
    String? cursor,
    int? limit,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayMusicItems,
      path: {'source': source},
      query: {
        'view': view,
        'q': ?q,
        'inside': ?inside,
        'cursor': ?cursor,
        'limit': ?limit?.toString(),
      },
      reader: reader,
    );
    return _decode(() => MusicPage.fromJson(_json(reply) as Json));
  }

  Future<MusicItem> displayMusicItem({
    required String source,
    required String item,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayMusicItem,
      path: {'source': source, 'item': item},
      reader: reader,
    );
    return _decode(() => MusicItem.fromJson(_json(reply) as Json));
  }

  Future<Reply> displayMusicArtwork({
    required String source,
    required String item,
    int? size,
    String? reader,
  }) async {
    return api.call(
      Operation.displayMusicArtwork,
      path: {'source': source, 'item': item},
      query: {'size': ?size?.toString()},
      reader: reader,
    );
  }

  Future<Reply> displayMusicAudio({
    required String source,
    required String item,
    String? reader,
  }) async {
    return api.call(
      Operation.displayMusicAudio,
      path: {'source': source, 'item': item},
      reader: reader,
    );
  }

  Future<MusicPlaying> displayMusicPlayer({
    required String source,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayMusicPlayer,
      path: {'source': source},
      reader: reader,
    );
    return _decode(() => MusicPlaying.fromJson(_json(reply) as Json));
  }

  Future<MusicPlaying> displayCommandMusicPlayer({
    required String source,
    required MusicCommand body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayCommandMusicPlayer,
      path: {'source': source},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => MusicPlaying.fromJson(_json(reply) as Json));
  }

  Future<MusicDestinations> displayMusicDestinations({
    required String source,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayMusicDestinations,
      path: {'source': source},
      reader: reader,
    );
    return _decode(() => MusicDestinations.fromJson(_json(reply) as Json));
  }

  Future<BookMusic> displayBookMusic({
    required String book,
    String? edition,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayBookMusic,
      path: {'book': book},
      query: {'edition': ?edition},
      reader: reader,
    );
    return _decode(() => BookMusic.fromJson(_json(reply) as Json));
  }

  Future<BookMusic> displaySetBookMusic({
    required String book,
    required BookMusicChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displaySetBookMusic,
      path: {'book': book},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => BookMusic.fromJson(_json(reply) as Json));
  }

  Future<MusicFollowed> displayFollowBookMusic({
    required String book,
    required MusicChapterChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayFollowBookMusic,
      path: {'book': book},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => MusicFollowed.fromJson(_json(reply) as Json));
  }

  Future<AudiobookList> displayAudiobooks({
    int? offset,
    int? limit,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayAudiobooks,
      query: {'offset': ?offset?.toString(), 'limit': ?limit?.toString()},
      reader: reader,
    );
    return _decode(() => AudiobookList.fromJson(_json(reply) as Json));
  }

  Future<AudiobookDetails> displayAudiobook({
    required String audiobook,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayAudiobook,
      path: {'audiobook': audiobook},
      reader: reader,
    );
    return _decode(() => AudiobookDetails.fromJson(_json(reply) as Json));
  }

  Future<Reply> displayAudiobookCover({
    required String audiobook,
    int? size,
    String? reader,
  }) async {
    return api.call(
      Operation.displayAudiobookCover,
      path: {'audiobook': audiobook},
      query: {'size': ?size?.toString()},
      reader: reader,
    );
  }

  Future<Reply> displayAudiobookPart({
    required String audiobook,
    required String part,
    String? reader,
  }) async {
    return api.call(
      Operation.displayAudiobookPart,
      path: {'audiobook': audiobook, 'part': part},
      reader: reader,
    );
  }

  Future<AudiobookPlace> displayAudiobookPlace({
    required String audiobook,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayAudiobookPlace,
      path: {'audiobook': audiobook},
      reader: reader,
    );
    return _decode(() => AudiobookPlace.fromJson(_json(reply) as Json));
  }

  Future<DisplayAudiobookPlaceSaved> displaySaveAudiobookPlace({
    required String audiobook,
    required DisplayAudiobookPlaceSave body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displaySaveAudiobookPlace,
      path: {'audiobook': audiobook},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(
      () => DisplayAudiobookPlaceSaved.fromJson(_json(reply) as Json),
    );
  }

  Future<ChapterPeople> displayChapterPeople({
    required String id,
    required String href,
    required int at,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayChapterPeople,
      path: {'id': id},
      query: {'href': href, 'at': at.toString()},
      reader: reader,
    );
    return _decode(() => ChapterPeople.fromJson(_json(reply) as Json));
  }

  Future<XrayIndex> displayXray({
    required String id,
    required String scope,
    String? href,
    int? from,
    int? to,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayXray,
      path: {'id': id},
      query: {
        'scope': scope,
        'href': ?href,
        'from': ?from?.toString(),
        'to': ?to?.toString(),
      },
      reader: reader,
    );
    return _decode(() => XrayIndex.fromJson(_json(reply) as Json));
  }

  Future<XrayPerson> displayXrayPerson({
    required String id,
    required String name_,
    String? describe,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayXrayPerson,
      path: {'id': id},
      query: {'name': name_, 'describe': ?describe},
      reader: reader,
    );
    return _decode(() => XrayPerson.fromJson(_json(reply) as Json));
  }

  Future<XrayPerson> displayRequestXrayDescription({
    required String id,
    required XrayDescription body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayRequestXrayDescription,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => XrayPerson.fromJson(_json(reply) as Json));
  }

  Future<ReadingLists> displayReadingLists({
    String? book,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayReadingLists,
      query: {'book': ?book},
      reader: reader,
    );
    return _decode(() => ReadingLists.fromJson(_json(reply) as Json));
  }

  Future<ReadingListDetail> displayReadingList({
    required String list,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayReadingList,
      path: {'list': list},
      reader: reader,
    );
    return _decode(() => ReadingListDetail.fromJson(_json(reply) as Json));
  }

  Future<void> displayReorderUpNext({
    required UpNextOrder body,
    String? reader,
  }) async {
    await api.call(
      Operation.displayReorderUpNext,
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<CredentialList> listDisplayCredentials({String? reader}) async {
    final reply = await api.call(
      Operation.listDisplayCredentials,
      reader: reader,
    );
    return _decode(() => CredentialList.fromJson(_json(reply) as Json));
  }

  Future<Reply> getDisplayCoversId({
    required String id,
    String? size,
    String? reader,
  }) async {
    return api.call(
      Operation.getDisplayCoversId,
      path: {'id': id},
      query: {'size': ?size},
      reader: reader,
    );
  }

  Future<NextIssue> displayNextIssue({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayNextIssue,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => NextIssue.fromJson(_json(reply) as Json));
  }

  Future<ReaderNotes> displayBookNotes({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayBookNotes,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => ReaderNotes.fromJson(_json(reply) as Json));
  }

  Future<ReaderNote> postDisplayBooksIdNotes({
    required String id,
    required ReaderNoteInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.postDisplayBooksIdNotes,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ReaderNote.fromJson(_json(reply) as Json));
  }

  Future<NoteDraft> postDisplayBooksIdNoteDrafts({
    required String id,
    required ReaderNoteInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.postDisplayBooksIdNoteDrafts,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => NoteDraft.fromJson(_json(reply) as Json));
  }

  Future<ReadingReach> postDisplayBooksIdReadToPlace({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.postDisplayBooksIdReadToPlace,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => ReadingReach.fromJson(_json(reply) as Json));
  }

  Future<DisplayBookOpen> postDisplayBooksIdOpen({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.postDisplayBooksIdOpen,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => DisplayBookOpen.fromJson(_json(reply) as Json));
  }

  Future<DisplaySectionContent> getDisplayEditionsEditionSection({
    required String edition,
    String? href,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getDisplayEditionsEditionSection,
      path: {'edition': edition},
      query: {'href': ?href},
      reader: reader,
    );
    return _decode(() => DisplaySectionContent.fromJson(_json(reply) as Json));
  }

  Future<DisplaySaveReply> putDisplayEditionsEditionProgress({
    required String edition,
    required DisplayProgressSave body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.putDisplayEditionsEditionProgress,
      path: {'edition': edition},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => DisplaySaveReply.fromJson(_json(reply) as Json));
  }

  Future<Checkpoint> getDisplayEditionsEditionProgress({
    required String edition,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getDisplayEditionsEditionProgress,
      path: {'edition': edition},
      reader: reader,
    );
    return _decode(() => Checkpoint.fromJson(_json(reply) as Json));
  }

  Future<ReadingReach> getDisplayEditionsEditionReadRangesReach({
    required String edition,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getDisplayEditionsEditionReadRangesReach,
      path: {'edition': edition},
      reader: reader,
    );
    return _decode(() => ReadingReach.fromJson(_json(reply) as Json));
  }

  Future<ReadingAck> postDisplayEditionsEditionReadRanges({
    required String edition,
    required ReadingBatch body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.postDisplayEditionsEditionReadRanges,
      path: {'edition': edition},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ReadingAck.fromJson(_json(reply) as Json));
  }

  Future<ReadingWriter> postDisplayEditionsEditionReadRangesWriter({
    required String edition,
    required ReadingWriterInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.postDisplayEditionsEditionReadRangesWriter,
      path: {'edition': edition},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ReadingWriter.fromJson(_json(reply) as Json));
  }

  Future<void> deleteDisplayEditionsEditionReadRangesWriterEpoch({
    required String edition,
    required String epoch,
    String? reader,
  }) async {
    await api.call(
      Operation.deleteDisplayEditionsEditionReadRangesWriterEpoch,
      path: {'edition': edition, 'epoch': epoch},
      reader: reader,
    );
  }

  Future<DisplayNowReply> putDisplayNow({
    required DisplayNowInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.putDisplayNow,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => DisplayNowReply.fromJson(_json(reply) as Json));
  }

  Future<void> putDisplayState({
    required DisplayStateInput body,
    String? reader,
  }) async {
    await api.call(
      Operation.putDisplayState,
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<void> deleteDisplayState({String? reader}) async {
    await api.call(Operation.deleteDisplayState, reader: reader);
  }

  Future<DisplayPhone> getDisplayPhone({String? reader}) async {
    final reply = await api.call(Operation.getDisplayPhone, reader: reader);
    return _decode(() => DisplayPhone.fromJson(_json(reply) as Json));
  }

  Future<DisplayWaiting> getDisplayCommands({
    String? after,
    int? wait,
    String? known,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getDisplayCommands,
      query: {'after': ?after, 'wait': ?wait?.toString(), 'known': ?known},
      reader: reader,
    );
    return _decode(() => DisplayWaiting.fromJson(_json(reply) as Json));
  }

  Future<CompletedChapters> getDisplayCompletedChapters({
    required String edition,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getDisplayCompletedChapters,
      path: {'edition': edition},
      reader: reader,
    );
    return _decode(() => CompletedChapters.fromJson(_json(reply) as Json));
  }

  Future<CompletedChapters> displayCompleteChapter({
    required String edition,
    required ChapterCompleteInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayCompleteChapter,
      path: {'edition': edition},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => CompletedChapters.fromJson(_json(reply) as Json));
  }

  Future<ChapterDebrief> displayChapterDebrief({
    required String id,
    required int chapter,
    String? href,
    int? at,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayChapterDebrief,
      path: {'id': id},
      query: {
        'chapter': chapter.toString(),
        'href': ?href,
        'at': ?at?.toString(),
      },
      reader: reader,
    );
    return _decode(() => ChapterDebrief.fromJson(_json(reply) as Json));
  }

  Future<PdfLayout> displayPdfLayout({
    required String edition,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayPdfLayout,
      path: {'edition': edition},
      reader: reader,
    );
    return _decode(() => PdfLayout.fromJson(_json(reply) as Json));
  }

  Future<PdfWords> displayPdfWords({
    required String edition,
    required String page,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayPdfWords,
      path: {'edition': edition, 'page': page},
      reader: reader,
    );
    return _decode(() => PdfWords.fromJson(_json(reply) as Json));
  }

  Future<Reply> displayPdfPage({
    required String edition,
    required String page,
    required int width,
    String? reader,
  }) async {
    return api.call(
      Operation.displayPdfPage,
      path: {'edition': edition, 'page': page},
      query: {'width': width.toString()},
      reader: reader,
    );
  }

  Future<ChapterMarkup> displayReaderChapterMarkup({
    required String edition,
    required String href,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayReaderChapterMarkup,
      path: {'edition': edition},
      query: {'href': href},
      reader: reader,
    );
    return _decode(() => ChapterMarkup.fromJson(_json(reply) as Json));
  }

  Future<Reply> displayReaderBookImage({
    required String edition,
    required String path,
    int? width,
    String? reader,
  }) async {
    return api.call(
      Operation.displayReaderBookImage,
      path: {'edition': edition},
      query: {'path': path, 'width': ?width?.toString()},
      reader: reader,
    );
  }

  Future<DisplayDevices> listDisplays({String? reader}) async {
    final reply = await api.call(Operation.listDisplays, reader: reader);
    return _decode(() => DisplayDevices.fromJson(_json(reply)));
  }

  Future<void> revokeDisplay({required String id, String? reader}) async {
    await api.call(Operation.revokeDisplay, path: {'id': id}, reader: reader);
  }

  Future<RemoteScreens> getDevicesNow({
    String? after,
    int? wait,
    String? known,
    int? input,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getDevicesNow,
      query: {
        'after': ?after,
        'wait': ?wait?.toString(),
        'known': ?known,
        'input': ?input?.toString(),
      },
      reader: reader,
    );
    return _decode(() => RemoteScreens.fromJson(_json(reply) as Json));
  }

  Future<RemoteNow> getDevicesIdNow({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getDevicesIdNow,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => RemoteNow.fromJson(_json(reply) as Json));
  }

  Future<void> postDevicesIdCommands({
    required String id,
    required RemoteCommandInput body,
    String? reader,
  }) async {
    await api.call(
      Operation.postDevicesIdCommands,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<ReaderDiagnostics> readerDiagnostics({String? reader}) async {
    final reply = await api.call(Operation.readerDiagnostics, reader: reader);
    return _decode(() => ReaderDiagnostics.fromJson(_json(reply) as Json));
  }

  Future<void> deleteReaderDiagnostics({String? reader}) async {
    await api.call(Operation.deleteReaderDiagnostics, reader: reader);
  }

  Future<DeviceReportsTaken> reportDiagnostics({
    required DeviceReports body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.reportDiagnostics,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => DeviceReportsTaken.fromJson(_json(reply) as Json));
  }

  Future<DeviceReportsTaken> displayReportDiagnostics({
    required DeviceReports body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayReportDiagnostics,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => DeviceReportsTaken.fromJson(_json(reply) as Json));
  }

  Future<ReaderDiagnostics> startDevelopmentMode({String? reader}) async {
    final reply = await api.call(
      Operation.startDevelopmentMode,
      reader: reader,
    );
    return _decode(() => ReaderDiagnostics.fromJson(_json(reply) as Json));
  }

  Future<ReaderDiagnostics> endDevelopmentMode({
    String? delete,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.endDevelopmentMode,
      query: {'delete': ?delete},
      reader: reader,
    );
    return _decode(() => ReaderDiagnostics.fromJson(_json(reply) as Json));
  }

  Future<Reply> readerDiagnosticsFile({String? reader}) async {
    return api.call(Operation.readerDiagnosticsFile, reader: reader);
  }

  Future<ServerDiagnostics> serverDiagnostics({String? reader}) async {
    final reply = await api.call(Operation.serverDiagnostics, reader: reader);
    return _decode(() => ServerDiagnostics.fromJson(_json(reply) as Json));
  }

  Future<void> deleteServerDiagnostics({String? reader}) async {
    await api.call(Operation.deleteServerDiagnostics, reader: reader);
  }

  Future<ServerProblemDetail> serverProblem({
    required String problem,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.serverProblem,
      path: {'problem': problem},
      reader: reader,
    );
    return _decode(() => ServerProblemDetail.fromJson(_json(reply) as Json));
  }

  Future<Reply> serverDiagnosticsFile({String? reader}) async {
    return api.call(Operation.serverDiagnosticsFile, reader: reader);
  }

  Future<ServerDiagnostics> setTelemetryCollector({
    required TelemetryCollectorInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.setTelemetryCollector,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ServerDiagnostics.fromJson(_json(reply) as Json));
  }

  Future<ServerDiagnostics> removeTelemetryCollector({String? reader}) async {
    final reply = await api.call(
      Operation.removeTelemetryCollector,
      reader: reader,
    );
    return _decode(() => ServerDiagnostics.fromJson(_json(reply) as Json));
  }

  Future<SessionState> sessionState({String? reader}) async {
    final reply = await api.call(Operation.sessionState, reader: reader);
    return _decode(() => SessionState.fromJson(_json(reply) as Json));
  }

  Future<SignedInDevices> listMyDevices({String? reader}) async {
    final reply = await api.call(Operation.listMyDevices, reader: reader);
    return _decode(() => SignedInDevices.fromJson(_json(reply) as Json));
  }

  Future<void> signOutMyOtherDevices({
    required SignOutOthers body,
    String? reader,
  }) async {
    await api.call(
      Operation.signOutMyOtherDevices,
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<void> renameMyDevice({
    required String id,
    required DeviceName body,
    String? reader,
  }) async {
    await api.call(
      Operation.renameMyDevice,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<void> signOutMyDevice({required String id, String? reader}) async {
    await api.call(Operation.signOutMyDevice, path: {'id': id}, reader: reader);
  }

  Future<PushTestResult> testMyDevice({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.testMyDevice,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => PushTestResult.fromJson(_json(reply) as Json));
  }

  Future<HouseholdDevices> adminReaderDevices({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.adminReaderDevices,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => HouseholdDevices.fromJson(_json(reply) as Json));
  }

  Future<void> adminSignOutReaderDevice({
    required String id,
    required String device,
    String? reader,
  }) async {
    await api.call(
      Operation.adminSignOutReaderDevice,
      path: {'id': id, 'device': device},
      reader: reader,
    );
  }

  Future<AdminAccess> adminAccess({String? reader}) async {
    final reply = await api.call(Operation.adminAccess, reader: reader);
    return _decode(() => AdminAccess.fromJson(_json(reply) as Json));
  }

  Future<AdminAccountCreated> createAdminAccount({
    required AdminAccountRequest body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.createAdminAccount,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AdminAccountCreated.fromJson(_json(reply) as Json));
  }

  Future<AdminDeviceSecret> openAdmin({
    required AdminOpenRequest body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.openAdmin,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AdminDeviceSecret.fromJson(_json(reply) as Json));
  }

  Future<PasskeyChallenge> adminPasskeyChallenge({String? reader}) async {
    final reply = await api.call(
      Operation.adminPasskeyChallenge,
      reader: reader,
    );
    return _decode(() => PasskeyChallenge.fromJson(_json(reply) as Json));
  }

  Future<AdminDeviceSecret> openAdminWithPasskey({
    required PasskeyFinish body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.openAdminWithPasskey,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AdminDeviceSecret.fromJson(_json(reply) as Json));
  }

  Future<AdminApproval> askForAdmin({String? reader}) async {
    final reply = await api.call(Operation.askForAdmin, reader: reader);
    return _decode(() => AdminApproval.fromJson(_json(reply) as Json));
  }

  Future<AdminDeviceSecret> finishAdminRequest({
    required AdminApprovalFinish body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.finishAdminRequest,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AdminDeviceSecret.fromJson(_json(reply) as Json));
  }

  Future<AdminApprovalRequests> adminRequests({String? reader}) async {
    final reply = await api.call(Operation.adminRequests, reader: reader);
    return _decode(() => AdminApprovalRequests.fromJson(_json(reply) as Json));
  }

  Future<void> answerAdminRequest({
    required String id,
    required AdminDecision body,
    String? reader,
  }) async {
    await api.call(
      Operation.answerAdminRequest,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<AdminDeviceSecret> linkAdminAccount({
    required AdminTrustRequest body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.linkAdminAccount,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AdminDeviceSecret.fromJson(_json(reply) as Json));
  }

  Future<void> unlinkAdminAccount({String? reader}) async {
    await api.call(Operation.unlinkAdminAccount, reader: reader);
  }

  Future<TrustedAdminDevices> adminTrustedDevices({String? reader}) async {
    final reply = await api.call(Operation.adminTrustedDevices, reader: reader);
    return _decode(() => TrustedAdminDevices.fromJson(_json(reply) as Json));
  }

  Future<void> adminDistrustDevice({required String id, String? reader}) async {
    await api.call(
      Operation.adminDistrustDevice,
      path: {'id': id},
      reader: reader,
    );
  }

  Future<ReaderCapabilities> readerCapabilities({String? reader}) async {
    final reply = await api.call(Operation.readerCapabilities, reader: reader);
    return _decode(() => ReaderCapabilities.fromJson(_json(reply) as Json));
  }

  Future<Shelf> readerShelf({
    String? query,
    String? cursor,
    String? author,
    String? series,
    String? status,
    String? sort,
    String? shelf,
    int? wpm,
    String? genre,
    int? minMinutes,
    int? maxMinutes,
    String? letters,
    int? at,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerShelf,
      query: {
        'query': ?query,
        'cursor': ?cursor,
        'author': ?author,
        'series': ?series,
        'status': ?status,
        'sort': ?sort,
        'shelf': ?shelf,
        'wpm': ?wpm?.toString(),
        'genre': ?genre,
        'minMinutes': ?minMinutes?.toString(),
        'maxMinutes': ?maxMinutes?.toString(),
        'letters': ?letters,
        'at': ?at?.toString(),
      },
      reader: reader,
    );
    return _decode(() => Shelf.fromJson(_json(reply) as Json));
  }

  Future<ShelfBook> bookDetail({required String id, String? reader}) async {
    final reply = await api.call(
      Operation.bookDetail,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => ShelfBook.fromJson(_json(reply) as Json));
  }

  Future<ReadingCopy> prepareBook({
    required String id,
    String? opening,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.prepareBook,
      path: {'id': id},
      query: {'opening': ?opening},
      reader: reader,
    );
    return _decode(() => ReadingCopy.fromJson(_json(reply) as Json));
  }

  Future<BookDetail> readerBookDetail({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerBookDetail,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => BookDetail.fromJson(_json(reply) as Json));
  }

  Future<NextIssue> readerNextIssue({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerNextIssue,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => NextIssue.fromJson(_json(reply) as Json));
  }

  Future<ReaderNotes> readerBookNotes({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerBookNotes,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => ReaderNotes.fromJson(_json(reply) as Json));
  }

  Future<ReaderNote> readerAddNote({
    required String id,
    required ReaderNoteInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerAddNote,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ReaderNote.fromJson(_json(reply) as Json));
  }

  Future<BookLoans> readerBookLoans({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerBookLoans,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => BookLoans.fromJson(_json(reply) as Json));
  }

  Future<BookLoans> readerLendBook({
    required String id,
    required LendInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerLendBook,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => BookLoans.fromJson(_json(reply) as Json));
  }

  Future<Reply> bookCover({
    required String id,
    String? of,
    String? size,
    String? reader,
  }) async {
    return api.call(
      Operation.bookCover,
      path: {'id': id},
      query: {'of': ?of, 'size': ?size},
      reader: reader,
    );
  }

  Future<BookOwnCover> chooseOwnCover({
    required String id,
    required Uint8List bytes,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.chooseOwnCover,
      path: {'id': id},
      archive: bytes,
      reader: reader,
    );
    return _decode(() => BookOwnCover.fromJson(_json(reply) as Json));
  }

  Future<BookOwnCover> takeBackOwnCover({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.takeBackOwnCover,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => BookOwnCover.fromJson(_json(reply) as Json));
  }

  Future<BookOwnCover> chooseDrawnCover({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.chooseDrawnCover,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => BookOwnCover.fromJson(_json(reply) as Json));
  }

  Future<AddedBookDetails> bookDetails({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.bookDetails,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => AddedBookDetails.fromJson(_json(reply) as Json));
  }

  Future<AddedBookDetails> editBookDetail({
    required String id,
    required String field,
    required AddedBookDetailInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.editBookDetail,
      path: {'id': id, 'field': field},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AddedBookDetails.fromJson(_json(reply) as Json));
  }

  Future<AddedBookDetails> restoreBookDetail({
    required String id,
    required String field,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.restoreBookDetail,
      path: {'id': id, 'field': field},
      reader: reader,
    );
    return _decode(() => AddedBookDetails.fromJson(_json(reply) as Json));
  }

  Future<ReaderBookmarks> readerBookmarks({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerBookmarks,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => ReaderBookmarks.fromJson(_json(reply) as Json));
  }

  Future<ReaderBookmark> readerAddBookmark({
    required String id,
    required ReaderBookmarkInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerAddBookmark,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ReaderBookmark.fromJson(_json(reply) as Json));
  }

  Future<RecapScopes> readerRecapScopes({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerRecapScopes,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => RecapScopes.fromJson(_json(reply) as Json));
  }

  Future<BookCatchUp> readerCatchUp({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerCatchUp,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => BookCatchUp.fromJson(_json(reply) as Json));
  }

  Stream<BookCatchUp> readerAskCatchUp({
    required String id,
    required CatchUpAsk body,
    String? reader,
    Completer<void>? cancellation,
    Duration? requestTimeout,
    int? lineLimit,
    int? limit,
  }) => api
      .lines(
        Operation.readerAskCatchUp,
        path: {'id': id},
        body: body.toJson(),
        reader: reader,
        cancellation: cancellation,
        requestTimeout: requestTimeout,
        lineLimit: lineLimit,
        limit: limit,
      )
      .map((line) => _decode(() => BookCatchUp.fromJson(_line(line) as Json)));

  Future<PreparedStudy> readerStudyPrepare({
    required String id,
    required StudyRequest body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerStudyPrepare,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => PreparedStudy.fromJson(_json(reply) as Json));
  }

  Future<SavedParagraph> readerSaveParagraph({
    required String id,
    required StudySave body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerSaveParagraph,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => SavedParagraph.fromJson(_json(reply) as Json));
  }

  Future<StudyPage> readerStudyRestore({
    required String id,
    required StudyRun body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerStudyRestore,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => StudyPage.fromJson(_json(reply) as Json));
  }

  Stream<StudyPage> readerStudyRun({
    required String id,
    required StudyRun body,
    String? reader,
    Completer<void>? cancellation,
    Duration? requestTimeout,
    int? lineLimit,
    int? limit,
  }) => api
      .lines(
        Operation.readerStudyRun,
        path: {'id': id},
        body: body.toJson(),
        reader: reader,
        cancellation: cancellation,
        requestTimeout: requestTimeout,
        lineLimit: lineLimit,
        limit: limit,
      )
      .map((line) => _decode(() => StudyPage.fromJson(_line(line) as Json)));

  Stream<StudyPage> readerStudy({
    required String id,
    required StudyRequest body,
    String? reader,
    Completer<void>? cancellation,
    Duration? requestTimeout,
    int? lineLimit,
    int? limit,
  }) => api
      .lines(
        Operation.readerStudy,
        path: {'id': id},
        body: body.toJson(),
        reader: reader,
        cancellation: cancellation,
        requestTimeout: requestTimeout,
        lineLimit: lineLimit,
        limit: limit,
      )
      .map((line) => _decode(() => StudyPage.fromJson(_line(line) as Json)));

  Future<AskAnswer> readerAsk({
    required String id,
    required AskRequest body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerAsk,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AskAnswer.fromJson(_json(reply) as Json));
  }

  Future<WordLookup> readerWord({
    required String id,
    required WordRequest body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerWord,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => WordLookup.fromJson(_json(reply) as Json));
  }

  Future<ChapterPeople> readerChapterPeople({
    required String id,
    required String href,
    required int at,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerChapterPeople,
      path: {'id': id},
      query: {'href': href, 'at': at.toString()},
      reader: reader,
    );
    return _decode(() => ChapterPeople.fromJson(_json(reply) as Json));
  }

  Future<XrayIndex> readerXray({
    required String id,
    required String scope,
    String? href,
    int? from,
    int? to,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerXray,
      path: {'id': id},
      query: {
        'scope': scope,
        'href': ?href,
        'from': ?from?.toString(),
        'to': ?to?.toString(),
      },
      reader: reader,
    );
    return _decode(() => XrayIndex.fromJson(_json(reply) as Json));
  }

  Future<XrayPerson> readerXrayPerson({
    required String id,
    required String name_,
    String? describe,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerXrayPerson,
      path: {'id': id},
      query: {'name': name_, 'describe': ?describe},
      reader: reader,
    );
    return _decode(() => XrayPerson.fromJson(_json(reply) as Json));
  }

  Future<XrayPerson> readerRequestXrayDescription({
    required String id,
    required XrayDescription body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerRequestXrayDescription,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => XrayPerson.fromJson(_json(reply) as Json));
  }

  Future<ReadingReach> postBooksIdReadToPlace({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.postBooksIdReadToPlace,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => ReadingReach.fromJson(_json(reply) as Json));
  }

  Future<ChapterDebrief> getBooksIdDebrief({
    required String id,
    required int chapter,
    String? href,
    int? at,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getBooksIdDebrief,
      path: {'id': id},
      query: {
        'chapter': chapter.toString(),
        'href': ?href,
        'at': ?at?.toString(),
      },
      reader: reader,
    );
    return _decode(() => ChapterDebrief.fromJson(_json(reply) as Json));
  }

  Future<NoteReviews> getBooksIdNotesReview({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getBooksIdNotesReview,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => NoteReviews.fromJson(_json(reply) as Json));
  }

  Future<Suggestions> bookMetadataSuggestions({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.bookMetadataSuggestions,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => Suggestions.fromJson(_json(reply) as Json));
  }

  Future<TestRound> readerTestMe({required String id, String? reader}) async {
    final reply = await api.call(
      Operation.readerTestMe,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => TestRound.fromJson(_json(reply) as Json));
  }

  Stream<TestJudged> readerJudgeTestMe({
    required String id,
    required TestJudge body,
    String? reader,
    Completer<void>? cancellation,
    Duration? requestTimeout,
    int? lineLimit,
    int? limit,
  }) => api
      .lines(
        Operation.readerJudgeTestMe,
        path: {'id': id},
        body: body.toJson(),
        reader: reader,
        cancellation: cancellation,
        requestTimeout: requestTimeout,
        lineLimit: lineLimit,
        limit: limit,
      )
      .map((line) => _decode(() => TestJudged.fromJson(_line(line) as Json)));

  Future<TestRound> displayTestMe({required String id, String? reader}) async {
    final reply = await api.call(
      Operation.displayTestMe,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => TestRound.fromJson(_json(reply) as Json));
  }

  Stream<TestJudged> displayJudgeTestMe({
    required String id,
    required TestJudge body,
    String? reader,
    Completer<void>? cancellation,
    Duration? requestTimeout,
    int? lineLimit,
    int? limit,
  }) => api
      .lines(
        Operation.displayJudgeTestMe,
        path: {'id': id},
        body: body.toJson(),
        reader: reader,
        cancellation: cancellation,
        requestTimeout: requestTimeout,
        lineLimit: lineLimit,
        limit: limit,
      )
      .map((line) => _decode(() => TestJudged.fromJson(_line(line) as Json)));

  Future<ChapterQuestions> readerChapterQuestion({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerChapterQuestion,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => ChapterQuestions.fromJson(_json(reply) as Json));
  }

  Future<void> readerAnswerChapterQuestion({
    required String id,
    required String question,
    required ChapterQuestionAnswer body,
    String? reader,
  }) async {
    await api.call(
      Operation.readerAnswerChapterQuestion,
      path: {'id': id, 'question': question},
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<void> readerSawChapterQuestion({
    required String id,
    required String question,
    required ChapterQuestionShown body,
    String? reader,
  }) async {
    await api.call(
      Operation.readerSawChapterQuestion,
      path: {'id': id, 'question': question},
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<List<ModelOption>> adminIntelligence({String? reader}) async {
    final reply = await api.call(Operation.adminIntelligence, reader: reader);
    return _decode(
      () => [
        for (final e in _json(reply) as List) ModelOption.fromJson(e as Json),
      ],
    );
  }

  Future<List<LocalProviderGrant>> listProviderGrants({
    String? model,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.listProviderGrants,
      query: {'model': ?model},
      reader: reader,
    );
    return _decode(
      () => [
        for (final e in _json(reply) as List)
          LocalProviderGrant.fromJson(e as Json),
      ],
    );
  }

  Future<LocalProviderGrant> changeProviderGrant({
    String? model,
    required String id,
    required LocalProviderGrantUpdate body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.changeProviderGrant,
      path: {'id': id},
      query: {'model': ?model},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => LocalProviderGrant.fromJson(_json(reply) as Json));
  }

  Future<SourceReplacementPreview> previewSourceReplacement({
    required LibraryConfiguration body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.previewSourceReplacement,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(
      () => SourceReplacementPreview.fromJson(_json(reply) as Json),
    );
  }

  Future<SourceReplacementResult> activateSourceReplacement({
    required SourceReplacementInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.activateSourceReplacement,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(
      () => SourceReplacementResult.fromJson(_json(reply) as Json),
    );
  }

  Future<SetupProgress> setupProgress({String? reader}) async {
    final reply = await api.call(Operation.setupProgress, reader: reader);
    return _decode(() => SetupProgress.fromJson(_json(reply) as Json));
  }

  Future<SetupProgress> changeSetup({
    required SetupChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.changeSetup,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => SetupProgress.fromJson(_json(reply) as Json));
  }

  Future<LibraryConfigured> connectKavita({
    required LibraryConfiguration body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.connectKavita,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => LibraryConfigured.fromJson(_json(reply) as Json));
  }

  Future<ApiKeyList> adminApiKeysList({String? reader}) async {
    final reply = await api.call(Operation.adminApiKeysList, reader: reader);
    return _decode(() => ApiKeyList.fromJson(_json(reply) as Json));
  }

  Future<ApiKeyCreated> adminApiKeyCreate({
    required ApiKeyInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.adminApiKeyCreate,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ApiKeyCreated.fromJson(_json(reply) as Json));
  }

  Future<void> adminApiKeyRevoke({required String id, String? reader}) async {
    await api.call(
      Operation.adminApiKeyRevoke,
      path: {'id': id},
      reader: reader,
    );
  }

  Future<ServerJobs> adminJobs({String? reader}) async {
    final reply = await api.call(Operation.adminJobs, reader: reader);
    return _decode(() => ServerJobs.fromJson(_json(reply) as Json));
  }

  Future<ServerJobs> startBackupJob({String? reader}) async {
    final reply = await api.call(Operation.startBackupJob, reader: reader);
    return _decode(() => ServerJobs.fromJson(_json(reply) as Json));
  }

  Future<ServerJobs> controlJob({
    required String id,
    required String action,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.controlJob,
      path: {'id': id, 'action': action},
      reader: reader,
    );
    return _decode(() => ServerJobs.fromJson(_json(reply) as Json));
  }

  Future<ServerBackups> serverBackups({String? reader}) async {
    final reply = await api.call(Operation.serverBackups, reader: reader);
    return _decode(() => ServerBackups.fromJson(_json(reply) as Json));
  }

  Future<BackupEffects> serverBackupEffects({
    required String name_,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.serverBackupEffects,
      path: {'name': name_},
      reader: reader,
    );
    return _decode(() => BackupEffects.fromJson(_json(reply) as Json));
  }

  Future<ServerBackups> deleteServerBackup({
    required String name_,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.deleteServerBackup,
      path: {'name': name_},
      reader: reader,
    );
    return _decode(() => ServerBackups.fromJson(_json(reply) as Json));
  }

  Future<ServerBackups> restoreServerBackup({
    required String name_,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.restoreServerBackup,
      path: {'name': name_},
      reader: reader,
    );
    return _decode(() => ServerBackups.fromJson(_json(reply) as Json));
  }

  Future<ServerGlance> serverGlance({String? reader}) async {
    final reply = await api.call(Operation.serverGlance, reader: reader);
    return _decode(() => ServerGlance.fromJson(_json(reply) as Json));
  }

  Future<ServerAlerts> serverAlerts({String? reader}) async {
    final reply = await api.call(Operation.serverAlerts, reader: reader);
    return _decode(() => ServerAlerts.fromJson(_json(reply) as Json));
  }

  Future<ServerAlerts> snoozeServerAlert({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.snoozeServerAlert,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => ServerAlerts.fromJson(_json(reply) as Json));
  }

  Future<ServerAddress> serverAddress({String? reader}) async {
    final reply = await api.call(Operation.serverAddress, reader: reader);
    return _decode(() => ServerAddress.fromJson(_json(reply) as Json));
  }

  Future<ServerAddress> chooseServerAddress({
    required AddressChoice body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.chooseServerAddress,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ServerAddress.fromJson(_json(reply) as Json));
  }

  Future<ServerUpdate> serverUpdate({String? reader}) async {
    final reply = await api.call(Operation.serverUpdate, reader: reader);
    return _decode(() => ServerUpdate.fromJson(_json(reply) as Json));
  }

  Future<ServerUpdate> startServerUpdate({
    required ServerVersionChoice body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.startServerUpdate,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ServerUpdate.fromJson(_json(reply) as Json));
  }

  Future<ServerUpdate> goBackServer({
    required ServerVersionChoice body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.goBackServer,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ServerUpdate.fromJson(_json(reply) as Json));
  }

  Future<ServerUpdate> chooseAutomaticUpdates({
    required AutomaticUpdates body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.chooseAutomaticUpdates,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ServerUpdate.fromJson(_json(reply) as Json));
  }

  Future<BackupStorageSaved> setBackupStorage({
    required BackupStorageChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.setBackupStorage,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => BackupStorageSaved.fromJson(_json(reply) as Json));
  }

  Future<ServerBackups> deleteBackupStorage({String? reader}) async {
    final reply = await api.call(Operation.deleteBackupStorage, reader: reader);
    return _decode(() => ServerBackups.fromJson(_json(reply) as Json));
  }

  Future<BackupStorageSaved> renewRecoveryKey({String? reader}) async {
    final reply = await api.call(Operation.renewRecoveryKey, reader: reader);
    return _decode(() => BackupStorageSaved.fromJson(_json(reply) as Json));
  }

  Future<ServerBackups> confirmRecoveryKey({
    required RecoveryKeyConfirmation body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.confirmRecoveryKey,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ServerBackups.fromJson(_json(reply) as Json));
  }

  Future<ServerBackups> copyBackupNow({String? reader}) async {
    final reply = await api.call(Operation.copyBackupNow, reader: reader);
    return _decode(() => ServerBackups.fromJson(_json(reply) as Json));
  }

  Future<BackupCopies> findBackupCopies({
    required BackupCopySearch body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.findBackupCopies,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => BackupCopies.fromJson(_json(reply) as Json));
  }

  Future<ServerBackups> restoreBackupCopy({
    required BackupCopyRestore body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.restoreBackupCopy,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ServerBackups.fromJson(_json(reply) as Json));
  }

  Future<AdminOverview> adminOverview({String? reader}) async {
    final reply = await api.call(Operation.adminOverview, reader: reader);
    return _decode(() => AdminOverview.fromJson(_json(reply) as Json));
  }

  Future<AgentRuntimeStatus> adminAgentRuntime({String? reader}) async {
    final reply = await api.call(Operation.adminAgentRuntime, reader: reader);
    return _decode(() => AgentRuntimeStatus.fromJson(_json(reply) as Json));
  }

  Future<void> adminUpdateAgentImage({
    required String program,
    String? reader,
  }) async {
    await api.call(
      Operation.adminUpdateAgentImage,
      path: {'program': program},
      reader: reader,
    );
  }

  Future<Reply> adminRollBackAgentImage({
    required String program,
    String? reader,
  }) async {
    return api.call(
      Operation.adminRollBackAgentImage,
      path: {'program': program},
      reader: reader,
    );
  }

  Future<AgentRecipes> adminSetAgentRecipeRegistry({
    required AgentRecipeRegistryInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.adminSetAgentRecipeRegistry,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AgentRecipes.fromJson(_json(reply) as Json));
  }

  Future<AgentRecipes> adminForgetAgentRecipeRegistry({String? reader}) async {
    final reply = await api.call(
      Operation.adminForgetAgentRecipeRegistry,
      reader: reader,
    );
    return _decode(() => AgentRecipes.fromJson(_json(reply) as Json));
  }

  Future<AgentRecipes> adminApproveAgentDownload({
    required String program,
    required AgentDownloadApproval body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.adminApproveAgentDownload,
      path: {'program': program},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AgentRecipes.fromJson(_json(reply) as Json));
  }

  Future<AdminReaders> adminReaders({String? reader}) async {
    final reply = await api.call(Operation.adminReaders, reader: reader);
    return _decode(() => AdminReaders.fromJson(_json(reply) as Json));
  }

  Future<List<ReaderUsage>> adminIntelligenceUsage({String? reader}) async {
    final reply = await api.call(
      Operation.adminIntelligenceUsage,
      reader: reader,
    );
    return _decode(
      () => [
        for (final e in _json(reply) as List) ReaderUsage.fromJson(e as Json),
      ],
    );
  }

  Future<ReaderPermissionsPage> adminReaderPermissions({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.adminReaderPermissions,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => ReaderPermissionsPage.fromJson(_json(reply) as Json));
  }

  Future<ReaderPermissionsPage> changeAdminReaderPermissions({
    required String id,
    required ReaderPermissions body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.changeAdminReaderPermissions,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ReaderPermissionsPage.fromJson(_json(reply) as Json));
  }

  Future<ReaderPermissionsPage> useGroupPermissions({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.useGroupPermissions,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => ReaderPermissionsPage.fromJson(_json(reply) as Json));
  }

  Future<AdminReaders> changeReaderRole({
    required String id,
    required AdminRoleChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.changeReaderRole,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AdminReaders.fromJson(_json(reply) as Json));
  }

  Future<ReaderPermissionsPage> unlinkReaderProviderAccount({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.unlinkReaderProviderAccount,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => ReaderPermissionsPage.fromJson(_json(reply) as Json));
  }

  Future<IdentitySetup> adminSignIn({String? reader}) async {
    final reply = await api.call(Operation.adminSignIn, reader: reader);
    return _decode(() => IdentitySetup.fromJson(_json(reply) as Json));
  }

  Future<IdentitySetup> setAdminSignIn({
    required IdentitySetupChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.setAdminSignIn,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => IdentitySetup.fromJson(_json(reply) as Json));
  }

  Future<IdentitySetup> removeAdminSignIn({String? reader}) async {
    final reply = await api.call(Operation.removeAdminSignIn, reader: reader);
    return _decode(() => IdentitySetup.fromJson(_json(reply) as Json));
  }

  Future<IdentitySetup> setGroupPermissions({
    required Object body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.setGroupPermissions,
      body: body,
      reader: reader,
    );
    return _decode(() => IdentitySetup.fromJson(_json(reply) as Json));
  }

  Future<List<FolderSource>> adminFolders({String? reader}) async {
    final reply = await api.call(Operation.adminFolders, reader: reader);
    return _decode(
      () => [
        for (final e in _json(reply) as List) FolderSource.fromJson(e as Json),
      ],
    );
  }

  Future<List<FolderUpload>> folderInbox({String? reader}) async {
    final reply = await api.call(Operation.folderInbox, reader: reader);
    return _decode(
      () => [
        for (final e in _json(reply) as List) FolderUpload.fromJson(e as Json),
      ],
    );
  }

  Future<FolderDone> folderUpload({
    required String name_,
    required Uint8List bytes,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.folderUpload,
      query: {'name': name_},
      archive: bytes,
      reader: reader,
    );
    return _decode(() => FolderDone.fromJson(_json(reply) as Json));
  }

  Future<FolderDone> folderFile({
    required String id,
    required FolderFile body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.folderFile,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => FolderDone.fromJson(_json(reply) as Json));
  }

  Future<FolderScan> folderScan({required String id, String? reader}) async {
    final reply = await api.call(
      Operation.folderScan,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => FolderScan.fromJson(_json(reply) as Json));
  }

  Future<List<FolderEntry>> folderEntries({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.folderEntries,
      path: {'id': id},
      reader: reader,
    );
    return _decode(
      () => [
        for (final e in _json(reply) as List) FolderEntry.fromJson(e as Json),
      ],
    );
  }

  Future<FolderDone> folderCorrect({
    required String id,
    required String book,
    required FolderPatch body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.folderCorrect,
      path: {'id': id, 'book': book},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => FolderDone.fromJson(_json(reply) as Json));
  }

  Future<AdminHome> adminHome({String? reader}) async {
    final reply = await api.call(Operation.adminHome, reader: reader);
    return _decode(() => AdminHome.fromJson(_json(reply) as Json));
  }

  Future<AdminHome> updateAdminHome({
    required AdminHomeChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.updateAdminHome,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AdminHome.fromJson(_json(reply) as Json));
  }

  Future<AdminHome> addAdminHomeDate({
    required AdminHomeDateInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.addAdminHomeDate,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AdminHome.fromJson(_json(reply) as Json));
  }

  Future<AdminHome> changeAdminHomeDate({
    required String id,
    required AdminHomeDateInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.changeAdminHomeDate,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AdminHome.fromJson(_json(reply) as Json));
  }

  Future<AdminHome> removeAdminHomeDate({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.removeAdminHomeDate,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => AdminHome.fromJson(_json(reply) as Json));
  }

  Future<AdminLibraries> adminLibraries({String? reader}) async {
    final reply = await api.call(Operation.adminLibraries, reader: reader);
    return _decode(() => AdminLibraries.fromJson(_json(reply) as Json));
  }

  Future<AdminLibraries> adminLibraryAdd({
    required NewLibrary body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.adminLibraryAdd,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AdminLibraries.fromJson(_json(reply) as Json));
  }

  Future<AdminLibraries> adminLibraryOrder({
    required LibraryOrder body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.adminLibraryOrder,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AdminLibraries.fromJson(_json(reply) as Json));
  }

  Future<AdminLibraries> adminLibraryEnable({
    required String id,
    required LibraryChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.adminLibraryEnable,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AdminLibraries.fromJson(_json(reply) as Json));
  }

  Future<AdminLibraries> adminLibraryRemove({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.adminLibraryRemove,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => AdminLibraries.fromJson(_json(reply) as Json));
  }

  Future<ServerSettings> adminSettings({String? reader}) async {
    final reply = await api.call(Operation.adminSettings, reader: reader);
    return _decode(() => ServerSettings.fromJson(_json(reply) as Json));
  }

  Future<ServerSettings> updateAdminSettings({
    required ServerSettings body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.updateAdminSettings,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ServerSettings.fromJson(_json(reply) as Json));
  }

  Future<AdminAuthor> adminAuthor({required String id, String? reader}) async {
    final reply = await api.call(
      Operation.adminAuthor,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => AdminAuthor.fromJson(_json(reply) as Json));
  }

  Future<AdminAuthor> adminAuthorBiographyReplace({
    required String id,
    required AuthorBiographyText body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.adminAuthorBiographyReplace,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AdminAuthor.fromJson(_json(reply) as Json));
  }

  Future<AdminAuthor> adminAuthorBiographyRemove({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.adminAuthorBiographyRemove,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => AdminAuthor.fromJson(_json(reply) as Json));
  }

  Future<AdminAuthor> adminAuthorBiographyFound({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.adminAuthorBiographyFound,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => AdminAuthor.fromJson(_json(reply) as Json));
  }

  Future<AdminAuthor> adminAuthorPortraitReplace({
    required String id,
    required Uint8List bytes,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.adminAuthorPortraitReplace,
      path: {'id': id},
      archive: bytes,
      reader: reader,
    );
    return _decode(() => AdminAuthor.fromJson(_json(reply) as Json));
  }

  Future<AdminAuthor> adminAuthorPortraitRemove({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.adminAuthorPortraitRemove,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => AdminAuthor.fromJson(_json(reply) as Json));
  }

  Future<AdminAuthor> adminAuthorPortraitFound({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.adminAuthorPortraitFound,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => AdminAuthor.fromJson(_json(reply) as Json));
  }

  Future<OutsideSources> adminSources({String? reader}) async {
    final reply = await api.call(Operation.adminSources, reader: reader);
    return _decode(() => OutsideSources.fromJson(_json(reply) as Json));
  }

  Future<OutsideSources> adminSourceSwitch({
    required String id,
    required OutsideSourceSwitch body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.adminSourceSwitch,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => OutsideSources.fromJson(_json(reply) as Json));
  }

  Future<OutsideSources> adminSourcesOrder({
    required String subject,
    required OutsideSourceOrder body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.adminSourcesOrder,
      path: {'subject': subject},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => OutsideSources.fromJson(_json(reply) as Json));
  }

  Future<AdminTidy> adminTidy({String? reader}) async {
    final reply = await api.call(Operation.adminTidy, reader: reader);
    return _decode(() => AdminTidy.fromJson(_json(reply) as Json));
  }

  Future<AdminTidy> adminTidyJoin({
    required TidyJoin body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.adminTidyJoin,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AdminTidy.fromJson(_json(reply) as Json));
  }

  Future<AdminTidy> adminTidyKeepApart({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.adminTidyKeepApart,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => AdminTidy.fromJson(_json(reply) as Json));
  }

  Future<AdminTidy> adminTidyUndo({required String id, String? reader}) async {
    final reply = await api.call(
      Operation.adminTidyUndo,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => AdminTidy.fromJson(_json(reply) as Json));
  }

  Future<CorrectedChapters> getCorrectedChapters({
    required String audiobook,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getCorrectedChapters,
      path: {'audiobook': audiobook},
      reader: reader,
    );
    return _decode(() => CorrectedChapters.fromJson(_json(reply) as Json));
  }

  Future<CorrectedChapters> correctChapter({
    required String audiobook,
    required ChapterCorrection body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.correctChapter,
      path: {'audiobook': audiobook},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => CorrectedChapters.fromJson(_json(reply) as Json));
  }

  Future<AdminAiTasks> listAdminAiTasks({String? reader}) async {
    final reply = await api.call(Operation.listAdminAiTasks, reader: reader);
    return _decode(() => AdminAiTasks.fromJson(_json(reply) as Json));
  }

  Future<AiTask> cancelAdminAiTask({required String id, String? reader}) async {
    final reply = await api.call(
      Operation.cancelAdminAiTask,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => AiTask.fromJson(_json(reply) as Json));
  }

  Future<FeedbackList> adminFeedback({String? reader}) async {
    final reply = await api.call(Operation.adminFeedback, reader: reader);
    return _decode(() => FeedbackList.fromJson(_json(reply) as Json));
  }

  Future<void> adminMarkFeedback({
    required String id,
    required FeedbackChange body,
    String? reader,
  }) async {
    await api.call(
      Operation.adminMarkFeedback,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<WorkMatches> workMatches({String? reader}) async {
    final reply = await api.call(Operation.workMatches, reader: reader);
    return _decode(() => WorkMatches.fromJson(_json(reply) as Json));
  }

  Future<WorkSplit> splitWorkCopy({
    required String work,
    required String copy,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.splitWorkCopy,
      path: {'work': work, 'copy': copy},
      reader: reader,
    );
    return _decode(() => WorkSplit.fromJson(_json(reply) as Json));
  }

  Future<void> decideDifferentWorks({
    required WorkPair body,
    String? reader,
  }) async {
    await api.call(
      Operation.decideDifferentWorks,
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<void> reverseWorkDecision({
    required String a,
    required String b,
    String? reader,
  }) async {
    await api.call(
      Operation.reverseWorkDecision,
      path: {'a': a, 'b': b},
      reader: reader,
    );
  }

  Future<void> postAdminFeedbackIdReply({
    required String id,
    required FeedbackReply body,
    String? reader,
  }) async {
    await api.call(
      Operation.postAdminFeedbackIdReply,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<List<CuratorGrant>> getAdminCuratorGrants({String? reader}) async {
    final reply = await api.call(
      Operation.getAdminCuratorGrants,
      reader: reader,
    );
    return _decode(
      () => [
        for (final e in _json(reply) as List) CuratorGrant.fromJson(e as Json),
      ],
    );
  }

  Future<CuratorGrant> putAdminCuratorGrantsId({
    required String id,
    required CuratorGrantUpdate body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.putAdminCuratorGrantsId,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => CuratorGrant.fromJson(_json(reply) as Json));
  }

  Future<AdminMetadataJobs> getAdminMetadataJobs({String? reader}) async {
    final reply = await api.call(
      Operation.getAdminMetadataJobs,
      reader: reader,
    );
    return _decode(() => AdminMetadataJobs.fromJson(_json(reply) as Json));
  }

  Future<MetadataJobSummary> postAdminMetadataJobsIdCancel({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.postAdminMetadataJobsIdCancel,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => MetadataJobSummary.fromJson(_json(reply) as Json));
  }

  Future<MetadataJobSummary> postAdminMetadataJobsIdRetry({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.postAdminMetadataJobsIdRetry,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => MetadataJobSummary.fromJson(_json(reply) as Json));
  }

  Future<PluginList> getAdminPlugins({String? reader}) async {
    final reply = await api.call(Operation.getAdminPlugins, reader: reader);
    return _decode(() => PluginList.fromJson(_json(reply) as Json));
  }

  Future<PluginInfo> adminInstallPlugin({
    required Uint8List bytes,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.adminInstallPlugin,
      archive: bytes,
      reader: reader,
    );
    return _decode(() => PluginInfo.fromJson(_json(reply) as Json));
  }

  Future<PluginList> setPluginDeveloper({
    required PluginDeveloperChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.setPluginDeveloper,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => PluginList.fromJson(_json(reply) as Json));
  }

  Future<void> deleteAdminPluginsId({
    required String id,
    String? deleteData,
    String? reader,
  }) async {
    await api.call(
      Operation.deleteAdminPluginsId,
      path: {'id': id},
      query: {'deleteData': ?deleteData},
      reader: reader,
    );
  }

  Future<PluginRegistryList> pluginRegistriesList({String? reader}) async {
    final reply = await api.call(
      Operation.pluginRegistriesList,
      reader: reader,
    );
    return _decode(() => PluginRegistryList.fromJson(_json(reply) as Json));
  }

  Future<PluginRegistry> pluginRegistryAdd({
    required PluginRegistryInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.pluginRegistryAdd,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => PluginRegistry.fromJson(_json(reply) as Json));
  }

  Future<void> pluginRegistryRemove({
    required String registry,
    String? reader,
  }) async {
    await api.call(
      Operation.pluginRegistryRemove,
      path: {'registry': registry},
      reader: reader,
    );
  }

  Future<void> pluginRegistryAccess({
    required String registry,
    required PluginPullAccess body,
    String? reader,
  }) async {
    await api.call(
      Operation.pluginRegistryAccess,
      path: {'registry': registry},
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<void> pluginRegistryRevoke({
    required String registry,
    String? reader,
  }) async {
    await api.call(
      Operation.pluginRegistryRevoke,
      path: {'registry': registry},
      reader: reader,
    );
  }

  Future<PluginRegistryListing> pluginRegistryListing({
    required String registry,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.pluginRegistryListing,
      path: {'registry': registry},
      reader: reader,
    );
    return _decode(() => PluginRegistryListing.fromJson(_json(reply) as Json));
  }

  Future<PluginInfo> pluginRegistryInstall({
    required String registry,
    required PluginRegistryInstall body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.pluginRegistryInstall,
      path: {'registry': registry},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => PluginInfo.fromJson(_json(reply) as Json));
  }

  Future<PluginInfo> adminPluginApprove({
    required String id,
    required Approval body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.adminPluginApprove,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => PluginInfo.fromJson(_json(reply) as Json));
  }

  Future<PluginInfo> adminPluginEnable({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.adminPluginEnable,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => PluginInfo.fromJson(_json(reply) as Json));
  }

  Future<PluginInfo> adminPluginDisable({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.adminPluginDisable,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => PluginInfo.fromJson(_json(reply) as Json));
  }

  Future<PluginInfo> adminPluginSettings({
    required String id,
    required SettingsChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.adminPluginSettings,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => PluginInfo.fromJson(_json(reply) as Json));
  }

  Future<PluginFolders> getAdminPluginFolders({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getAdminPluginFolders,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => PluginFolders.fromJson(_json(reply) as Json));
  }

  Future<PluginFolders> addAdminPluginFolder({
    required String id,
    required PluginFolderChoice body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.addAdminPluginFolder,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => PluginFolders.fromJson(_json(reply) as Json));
  }

  Future<PluginFolders> removeAdminPluginFolder({
    required String id,
    required String folder,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.removeAdminPluginFolder,
      path: {'id': id, 'folder': folder},
      reader: reader,
    );
    return _decode(() => PluginFolders.fromJson(_json(reply) as Json));
  }

  Future<void> lookAdminPluginFolders({
    required String id,
    String? reader,
  }) async {
    await api.call(
      Operation.lookAdminPluginFolders,
      path: {'id': id},
      reader: reader,
    );
  }

  Future<Marketplace> getMarketplace({String? reader}) async {
    final reply = await api.call(Operation.getMarketplace, reader: reader);
    return _decode(() => Marketplace.fromJson(_json(reply) as Json));
  }

  Future<void> removeMarketplaceItem({
    required String id,
    String? signIns,
    String? reader,
  }) async {
    await api.call(
      Operation.removeMarketplaceItem,
      path: {'id': id},
      query: {'signIns': ?signIns},
      reader: reader,
    );
  }

  Future<MarketplaceItem> getMarketplaceItem({
    required String id,
    required MarketplaceGet body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getMarketplaceItem,
      path: {'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => MarketplaceItem.fromJson(_json(reply) as Json));
  }

  Future<MarketplaceItem> cancelMarketplaceItem({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.cancelMarketplaceItem,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => MarketplaceItem.fromJson(_json(reply) as Json));
  }

  Future<PluginUpdates> getPluginUpdates({String? reader}) async {
    final reply = await api.call(Operation.getPluginUpdates, reader: reader);
    return _decode(() => PluginUpdates.fromJson(_json(reply) as Json));
  }

  Future<PluginUpdates> setPluginUpdates({
    required PluginUpdatesChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.setPluginUpdates,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => PluginUpdates.fromJson(_json(reply) as Json));
  }

  Future<PluginUpdatesStarted> updateAllPlugins({String? reader}) async {
    final reply = await api.call(Operation.updateAllPlugins, reader: reader);
    return _decode(() => PluginUpdatesStarted.fromJson(_json(reply) as Json));
  }

  Future<PluginUpdates> updatePlugin({
    required String kind,
    required String id,
    required MarketplaceGet body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.updatePlugin,
      path: {'kind': kind, 'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => PluginUpdates.fromJson(_json(reply) as Json));
  }

  Future<PluginUpdates> postponePluginUpdate({
    required String kind,
    required String id,
    required PluginUpdateLater body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.postponePluginUpdate,
      path: {'kind': kind, 'id': id},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => PluginUpdates.fromJson(_json(reply) as Json));
  }

  Future<PluginUpdates> goBackPluginUpdate({
    required String kind,
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.goBackPluginUpdate,
      path: {'kind': kind, 'id': id},
      reader: reader,
    );
    return _decode(() => PluginUpdates.fromJson(_json(reply) as Json));
  }

  Future<Home> readerHome({
    String? query,
    int? wpm,
    int? utcOffset,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerHome,
      query: {
        'query': ?query,
        'wpm': ?wpm?.toString(),
        'utcOffset': ?utcOffset?.toString(),
      },
      reader: reader,
    );
    return _decode(() => Home.fromJson(_json(reply) as Json));
  }

  Future<Authors> readerAuthors({int? covers, String? reader}) async {
    final reply = await api.call(
      Operation.readerAuthors,
      query: {'covers': ?covers?.toString()},
      reader: reader,
    );
    return _decode(() => Authors.fromJson(_json(reply) as Json));
  }

  Future<AuthorDetail> readerAuthorDetail({
    required String id,
    String? language,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerAuthorDetail,
      path: {'id': id},
      query: {'language': ?language},
      reader: reader,
    );
    return _decode(() => AuthorDetail.fromJson(_json(reply) as Json));
  }

  Future<Reply> readerAuthorPortrait({
    required String id,
    String? size,
    String? v,
    String? reader,
  }) async {
    return api.call(
      Operation.readerAuthorPortrait,
      path: {'id': id},
      query: {'size': ?size, 'v': ?v},
      reader: reader,
    );
  }

  Future<Genres> readerGenres({int? covers, String? reader}) async {
    final reply = await api.call(
      Operation.readerGenres,
      query: {'covers': ?covers?.toString()},
      reader: reader,
    );
    return _decode(() => Genres.fromJson(_json(reply) as Json));
  }

  Future<SeriesGroups> readerSeries({int? covers, String? reader}) async {
    final reply = await api.call(
      Operation.readerSeries,
      query: {'covers': ?covers?.toString()},
      reader: reader,
    );
    return _decode(() => SeriesGroups.fromJson(_json(reply) as Json));
  }

  Future<SeriesDetail> readerSeriesDetail({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerSeriesDetail,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => SeriesDetail.fromJson(_json(reply) as Json));
  }

  Future<Showcase> showcase({String? reader}) async {
    final reply = await api.call(Operation.showcase, reader: reader);
    return _decode(() => Showcase.fromJson(_json(reply) as Json));
  }

  Future<Reply> showcaseCover({required String slot, String? reader}) async {
    return api.call(
      Operation.showcaseCover,
      path: {'slot': slot},
      reader: reader,
    );
  }

  Future<SpeechService> getAdminSpeech({String? reader}) async {
    final reply = await api.call(Operation.getAdminSpeech, reader: reader);
    return _decode(() => SpeechService.fromJson(_json(reply) as Json));
  }

  Future<SpeechService> setAdminSpeech({
    required SpeechServiceChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.setAdminSpeech,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => SpeechService.fromJson(_json(reply) as Json));
  }

  Future<void> deleteAdminSpeech({String? reader}) async {
    await api.call(Operation.deleteAdminSpeech, reader: reader);
  }

  Future<SpeechSpeakers> getMeSpeech({String? reader}) async {
    final reply = await api.call(Operation.getMeSpeech, reader: reader);
    return _decode(() => SpeechSpeakers.fromJson(_json(reply) as Json));
  }

  Future<SpeechSpeakers> setMeSpeechSpeaker({
    required String speaker,
    required SpeechConsent body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.setMeSpeechSpeaker,
      path: {'speaker': speaker},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => SpeechSpeakers.fromJson(_json(reply) as Json));
  }

  Future<SpeechVoices> getMeSpeechVoices({
    required String speaker,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getMeSpeechVoices,
      path: {'speaker': speaker},
      reader: reader,
    );
    return _decode(() => SpeechVoices.fromJson(_json(reply) as Json));
  }

  Future<Reply> readMeSpeech({
    required String speaker,
    required SpeechPassage body,
    String? reader,
  }) async {
    return api.call(
      Operation.readMeSpeech,
      path: {'speaker': speaker},
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<Reply> readSpeechWithTimes({
    required String speaker,
    required SpeechPassage body,
    String? reader,
  }) async {
    return api.call(
      Operation.readSpeechWithTimes,
      path: {'speaker': speaker},
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<AdminMusic> getAdminMusic({String? reader}) async {
    final reply = await api.call(Operation.getAdminMusic, reader: reader);
    return _decode(() => AdminMusic.fromJson(_json(reply) as Json));
  }

  Future<AdminMusic> setAdminMusicReaders({
    required String source,
    required MusicReaders body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.setAdminMusicReaders,
      path: {'source': source},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AdminMusic.fromJson(_json(reply) as Json));
  }

  Future<MusicSources> getMeMusic({String? reader}) async {
    final reply = await api.call(Operation.getMeMusic, reader: reader);
    return _decode(() => MusicSources.fromJson(_json(reply) as Json));
  }

  Future<MusicPage> getMeMusicItems({
    required String source,
    required String view,
    String? q,
    String? inside,
    String? cursor,
    int? limit,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getMeMusicItems,
      path: {'source': source},
      query: {
        'view': view,
        'q': ?q,
        'inside': ?inside,
        'cursor': ?cursor,
        'limit': ?limit?.toString(),
      },
      reader: reader,
    );
    return _decode(() => MusicPage.fromJson(_json(reply) as Json));
  }

  Future<MusicItem> getMeMusicItem({
    required String source,
    required String item,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getMeMusicItem,
      path: {'source': source, 'item': item},
      reader: reader,
    );
    return _decode(() => MusicItem.fromJson(_json(reply) as Json));
  }

  Future<Reply> getMeMusicArtwork({
    required String source,
    required String item,
    int? size,
    String? reader,
  }) async {
    return api.call(
      Operation.getMeMusicArtwork,
      path: {'source': source, 'item': item},
      query: {'size': ?size?.toString()},
      reader: reader,
    );
  }

  Future<Reply> getMeMusicAudio({
    required String source,
    required String item,
    String? reader,
  }) async {
    return api.call(
      Operation.getMeMusicAudio,
      path: {'source': source, 'item': item},
      reader: reader,
    );
  }

  Future<MusicPlaying> getMeMusicPlayer({
    required String source,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getMeMusicPlayer,
      path: {'source': source},
      reader: reader,
    );
    return _decode(() => MusicPlaying.fromJson(_json(reply) as Json));
  }

  Future<MusicPlaying> commandMeMusicPlayer({
    required String source,
    required MusicCommand body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.commandMeMusicPlayer,
      path: {'source': source},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => MusicPlaying.fromJson(_json(reply) as Json));
  }

  Future<MusicDestinations> getMeMusicDestinations({
    required String source,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getMeMusicDestinations,
      path: {'source': source},
      reader: reader,
    );
    return _decode(() => MusicDestinations.fromJson(_json(reply) as Json));
  }

  Future<MusicDestinations> chooseMeMusicDestination({
    required String source,
    required MusicDestinationChoice body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.chooseMeMusicDestination,
      path: {'source': source},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => MusicDestinations.fromJson(_json(reply) as Json));
  }

  Future<MusicDestinations> leaveMeMusicDestination({
    required String source,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.leaveMeMusicDestination,
      path: {'source': source},
      reader: reader,
    );
    return _decode(() => MusicDestinations.fromJson(_json(reply) as Json));
  }

  Future<BookMusic> getMeBookMusic({
    required String book,
    String? edition,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getMeBookMusic,
      path: {'book': book},
      query: {'edition': ?edition},
      reader: reader,
    );
    return _decode(() => BookMusic.fromJson(_json(reply) as Json));
  }

  Future<BookMusic> setMeBookMusic({
    required String book,
    required BookMusicChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.setMeBookMusic,
      path: {'book': book},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => BookMusic.fromJson(_json(reply) as Json));
  }

  Future<MusicFollowed> followMeBookMusic({
    required String book,
    required MusicChapterChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.followMeBookMusic,
      path: {'book': book},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => MusicFollowed.fromJson(_json(reply) as Json));
  }

  Future<AudiobookList> getAudiobooks({
    int? offset,
    int? limit,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getAudiobooks,
      query: {'offset': ?offset?.toString(), 'limit': ?limit?.toString()},
      reader: reader,
    );
    return _decode(() => AudiobookList.fromJson(_json(reply) as Json));
  }

  Future<AudiobookDetails> getAudiobook({
    required String audiobook,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getAudiobook,
      path: {'audiobook': audiobook},
      reader: reader,
    );
    return _decode(() => AudiobookDetails.fromJson(_json(reply) as Json));
  }

  Future<Reply> getAudiobookCover({
    required String audiobook,
    int? size,
    String? reader,
  }) async {
    return api.call(
      Operation.getAudiobookCover,
      path: {'audiobook': audiobook},
      query: {'size': ?size?.toString()},
      reader: reader,
    );
  }

  Future<Reply> getAudiobookPart({
    required String audiobook,
    required String part,
    String? reader,
  }) async {
    return api.call(
      Operation.getAudiobookPart,
      path: {'audiobook': audiobook, 'part': part},
      reader: reader,
    );
  }

  Future<AudiobookPlace> getAudiobookPlace({
    required String audiobook,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getAudiobookPlace,
      path: {'audiobook': audiobook},
      reader: reader,
    );
    return _decode(() => AudiobookPlace.fromJson(_json(reply) as Json));
  }

  Future<AudiobookPlace> saveAudiobookPlace({
    required String audiobook,
    required AudiobookPlaceSave body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.saveAudiobookPlace,
      path: {'audiobook': audiobook},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AudiobookPlace.fromJson(_json(reply) as Json));
  }

  Future<ScreenLinks> adminScreenLinks({
    required String book,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.adminScreenLinks,
      query: {'book': book},
      reader: reader,
    );
    return _decode(() => ScreenLinks.fromJson(_json(reply) as Json));
  }

  Future<ScreenLinks> adminScreenLinkAdd({
    required ScreenLinkNew body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.adminScreenLinkAdd,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ScreenLinks.fromJson(_json(reply) as Json));
  }

  Future<ScreenLinks> adminScreenLinkChange({
    required String link,
    required String book,
    required ScreenLinkChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.adminScreenLinkChange,
      path: {'link': link},
      query: {'book': book},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ScreenLinks.fromJson(_json(reply) as Json));
  }

  Future<ScreenLinks> adminScreenLinkRemove({
    required String link,
    required String book,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.adminScreenLinkRemove,
      path: {'link': link},
      query: {'book': book},
      reader: reader,
    );
    return _decode(() => ScreenLinks.fromJson(_json(reply) as Json));
  }

  Future<ScreenFilms> adminScreenFilms({String? words, String? reader}) async {
    final reply = await api.call(
      Operation.adminScreenFilms,
      query: {'words': ?words},
      reader: reader,
    );
    return _decode(() => ScreenFilms.fromJson(_json(reply) as Json));
  }

  Future<BookScreen> getBookScreen({
    required String book,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getBookScreen,
      path: {'book': book},
      reader: reader,
    );
    return _decode(() => BookScreen.fromJson(_json(reply) as Json));
  }

  Future<BookScreen> displayBookScreen({
    required String book,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayBookScreen,
      path: {'book': book},
      reader: reader,
    );
    return _decode(() => BookScreen.fromJson(_json(reply) as Json));
  }

  Future<BookTrailers> displayTrailers({String? reader}) async {
    final reply = await api.call(Operation.displayTrailers, reader: reader);
    return _decode(() => BookTrailers.fromJson(_json(reply) as Json));
  }

  Future<AdminVideo> getAdminVideo({String? reader}) async {
    final reply = await api.call(Operation.getAdminVideo, reader: reader);
    return _decode(() => AdminVideo.fromJson(_json(reply) as Json));
  }

  Future<AdminVideo> setAdminVideoReaders({
    required String source,
    required VideoReaders body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.setAdminVideoReaders,
      path: {'source': source},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AdminVideo.fromJson(_json(reply) as Json));
  }

  Future<VideoShelf> getVideo({
    String? kind,
    String? query,
    String? order,
    String? after,
    int? limit,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getVideo,
      query: {
        'kind': ?kind,
        'query': ?query,
        'order': ?order,
        'after': ?after,
        'limit': ?limit?.toString(),
      },
      reader: reader,
    );
    return _decode(() => VideoShelf.fromJson(_json(reply) as Json));
  }

  Future<VideoCards> getVideoContinue({String? reader}) async {
    final reply = await api.call(Operation.getVideoContinue, reader: reader);
    return _decode(() => VideoCards.fromJson(_json(reply) as Json));
  }

  Future<VideoWork> getVideoWork({required String work, String? reader}) async {
    final reply = await api.call(
      Operation.getVideoWork,
      path: {'work': work},
      reader: reader,
    );
    return _decode(() => VideoWork.fromJson(_json(reply) as Json));
  }

  Future<Reply> getVideoArtwork({
    required String work,
    required String picture,
    int? width,
    String? v,
    String? reader,
  }) async {
    return api.call(
      Operation.getVideoArtwork,
      path: {'work': work, 'picture': picture},
      query: {'width': ?width?.toString(), 'v': ?v},
      reader: reader,
    );
  }

  Future<VideoPlay> playVideo({
    required String work,
    required VideoPlayRequest body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.playVideo,
      path: {'work': work},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => VideoPlay.fromJson(_json(reply) as Json));
  }

  Future<void> setVideoWatched({
    required String work,
    required VideoWatchedChange body,
    String? reader,
  }) async {
    await api.call(
      Operation.setVideoWatched,
      path: {'work': work},
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<void> reportVideo({
    required String play,
    required VideoReport body,
    String? reader,
  }) async {
    await api.call(
      Operation.reportVideo,
      path: {'play': play},
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<void> endVideo({required String play, String? reader}) async {
    await api.call(Operation.endVideo, path: {'play': play}, reader: reader);
  }

  Future<void> setVideoOffTv({
    required String work,
    required VideoOffTvChange body,
    String? reader,
  }) async {
    await api.call(
      Operation.setVideoOffTv,
      path: {'work': work},
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<VideoHistory> getVideoHistory({int? before, String? reader}) async {
    final reply = await api.call(
      Operation.getVideoHistory,
      query: {'before': ?before?.toString()},
      reader: reader,
    );
    return _decode(() => VideoHistory.fromJson(_json(reply) as Json));
  }

  Future<void> forgetVideoHistory({String? reader}) async {
    await api.call(Operation.forgetVideoHistory, reader: reader);
  }

  Future<Reply> playPart({
    required String part,
    String? ticket,
    String? reader,
  }) async {
    return api.call(
      Operation.playPart,
      path: {'part': part},
      query: {'ticket': ?ticket},
      reader: reader,
    );
  }

  Future<VideoSubtitles> playSubtitles({
    required String part,
    String? ticket,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.playSubtitles,
      path: {'part': part},
      query: {'ticket': ?ticket},
      reader: reader,
    );
    return _decode(() => VideoSubtitles.fromJson(_json(reply) as Json));
  }

  Future<Reply> playSubtitleFile({
    required String part,
    required String track,
    String? ticket,
    String? reader,
  }) async {
    return api.call(
      Operation.playSubtitleFile,
      path: {'part': part, 'track': track},
      query: {'ticket': ?ticket},
      reader: reader,
    );
  }

  Future<VideoShelf> displayVideo({
    String? kind,
    String? query,
    String? order,
    String? after,
    int? limit,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayVideo,
      query: {
        'kind': ?kind,
        'query': ?query,
        'order': ?order,
        'after': ?after,
        'limit': ?limit?.toString(),
      },
      reader: reader,
    );
    return _decode(() => VideoShelf.fromJson(_json(reply) as Json));
  }

  Future<VideoCards> displayVideoContinue({String? reader}) async {
    final reply = await api.call(
      Operation.displayVideoContinue,
      reader: reader,
    );
    return _decode(() => VideoCards.fromJson(_json(reply) as Json));
  }

  Future<VideoWork> displayVideoWork({
    required String work,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayVideoWork,
      path: {'work': work},
      reader: reader,
    );
    return _decode(() => VideoWork.fromJson(_json(reply) as Json));
  }

  Future<Reply> displayVideoArtwork({
    required String work,
    required String picture,
    int? width,
    String? v,
    String? reader,
  }) async {
    return api.call(
      Operation.displayVideoArtwork,
      path: {'work': work, 'picture': picture},
      query: {'width': ?width?.toString(), 'v': ?v},
      reader: reader,
    );
  }

  Future<VideoPlay> displayVideoPlay({
    required String work,
    required VideoPlayRequest body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.displayVideoPlay,
      path: {'work': work},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => VideoPlay.fromJson(_json(reply) as Json));
  }

  Future<void> displayVideoWatched({
    required String work,
    required VideoWatchedChange body,
    String? reader,
  }) async {
    await api.call(
      Operation.displayVideoWatched,
      path: {'work': work},
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<void> displayVideoReport({
    required String play,
    required VideoReport body,
    String? reader,
  }) async {
    await api.call(
      Operation.displayVideoReport,
      path: {'play': play},
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<void> displayVideoEnd({required String play, String? reader}) async {
    await api.call(
      Operation.displayVideoEnd,
      path: {'play': play},
      reader: reader,
    );
  }

  Future<VoiceService> getAdminVoice({String? reader}) async {
    final reply = await api.call(Operation.getAdminVoice, reader: reader);
    return _decode(() => VoiceService.fromJson(_json(reply) as Json));
  }

  Future<VoiceService> setAdminVoice({
    required VoiceServiceChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.setAdminVoice,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => VoiceService.fromJson(_json(reply) as Json));
  }

  Future<void> deleteAdminVoice({String? reader}) async {
    await api.call(Operation.deleteAdminVoice, reader: reader);
  }

  Future<VoiceService> setAdminVoiceFirst({
    required VoiceFirstAgent body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.setAdminVoiceFirst,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => VoiceService.fromJson(_json(reply) as Json));
  }

  Future<VoiceService> setAdminOwnerVoice({
    required String agent,
    required OwnerVoiceChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.setAdminOwnerVoice,
      path: {'agent': agent},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => VoiceService.fromJson(_json(reply) as Json));
  }

  Future<VoiceTest> testAdminVoice({String? reader}) async {
    final reply = await api.call(Operation.testAdminVoice, reader: reader);
    return _decode(() => VoiceTest.fromJson(_json(reply) as Json));
  }

  Future<VoiceAgents> getMeVoiceAgents({String? thread, String? reader}) async {
    final reply = await api.call(
      Operation.getMeVoiceAgents,
      query: {'thread': ?thread},
      reader: reader,
    );
    return _decode(() => VoiceAgents.fromJson(_json(reply) as Json));
  }

  Future<VoiceAgents> setMeVoiceAgent({
    required String agent,
    String? thread,
    required VoiceAgentChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.setMeVoiceAgent,
      path: {'agent': agent},
      query: {'thread': ?thread},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => VoiceAgents.fromJson(_json(reply) as Json));
  }

  Future<VoiceReceipt> getMeVoiceAction({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getMeVoiceAction,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => VoiceReceipt.fromJson(_json(reply) as Json));
  }

  Future<VoiceReceipt> undoMeVoiceAction({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.undoMeVoiceAction,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => VoiceReceipt.fromJson(_json(reply) as Json));
  }

  Future<void> readyMeVoice({String? reader}) async {
    await api.call(Operation.readyMeVoice, reader: reader);
  }

  Future<Reply> sampleMeVoiceAgent({
    required String agent,
    required VoiceSampleRequest body,
    String? reader,
  }) async {
    return api.call(
      Operation.sampleMeVoiceAgent,
      path: {'agent': agent},
      body: body.toJson(),
      reader: reader,
    );
  }

  Future<ServerRelease> release({String? reader}) async {
    final reply = await api.call(Operation.release, reader: reader);
    return _decode(() => ServerRelease.fromJson(_json(reply) as Json));
  }

  Future<ServerJobs> readerJobs({String? reader}) async {
    final reply = await api.call(Operation.readerJobs, reader: reader);
    return _decode(() => ServerJobs.fromJson(_json(reply) as Json));
  }

  Future<SearchResults> readerSearch({
    String? query,
    int? covers,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerSearch,
      query: {'query': ?query, 'covers': ?covers?.toString()},
      reader: reader,
    );
    return _decode(() => SearchResults.fromJson(_json(reply) as Json));
  }

  Future<BorrowedLoan> readerRenewLoan({
    required String loan,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerRenewLoan,
      path: {'loan': loan},
      reader: reader,
    );
    return _decode(() => BorrowedLoan.fromJson(_json(reply) as Json));
  }

  Future<void> readerEndLoan({required String loan, String? reader}) async {
    await api.call(
      Operation.readerEndLoan,
      path: {'loan': loan},
      reader: reader,
    );
  }

  Future<void> readerDeleteBookmark({
    required String bookmark,
    String? reader,
  }) async {
    await api.call(
      Operation.readerDeleteBookmark,
      path: {'bookmark': bookmark},
      reader: reader,
    );
  }

  Future<ReaderNote> readerChangeNote({
    required String note,
    required ReaderNoteChange body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerChangeNote,
      path: {'note': note},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ReaderNote.fromJson(_json(reply) as Json));
  }

  Future<void> readerDeleteNote({
    required String note,
    int? expectedRevision,
    String? reader,
  }) async {
    await api.call(
      Operation.readerDeleteNote,
      path: {'note': note},
      query: {'expectedRevision': ?expectedRevision?.toString()},
      reader: reader,
    );
  }

  Future<List<NoteSearchHit>> getNotesSearch({
    String? q,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getNotesSearch,
      query: {'q': ?q},
      reader: reader,
    );
    return _decode(
      () => [
        for (final e in _json(reply) as List) NoteSearchHit.fromJson(e as Json),
      ],
    );
  }

  Future<ReaderNote> postNotesNotePlace({
    required String note,
    required NotePlace body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.postNotesNotePlace,
      path: {'note': note},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ReaderNote.fromJson(_json(reply) as Json));
  }

  Future<void> postNotesNoteLeave({
    required String note,
    String? reader,
  }) async {
    await api.call(
      Operation.postNotesNoteLeave,
      path: {'note': note},
      reader: reader,
    );
  }

  Future<NoteSuggestions> getNotesSuggestions({
    String? book,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getNotesSuggestions,
      query: {'book': ?book},
      reader: reader,
    );
    return _decode(() => NoteSuggestions.fromJson(_json(reply) as Json));
  }

  Future<SuggestionsAccepted> postNotesSuggestionsAccept({
    required AcceptSuggestions body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.postNotesSuggestionsAccept,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => SuggestionsAccepted.fromJson(_json(reply) as Json));
  }

  Future<void> postNotesSuggestionsSuggestionSkip({
    required String suggestion,
    String? reader,
  }) async {
    await api.call(
      Operation.postNotesSuggestionsSuggestionSkip,
      path: {'suggestion': suggestion},
      reader: reader,
    );
  }

  Future<NoteRevisions> getNotesNoteRevisions({
    required String note,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.getNotesNoteRevisions,
      path: {'note': note},
      reader: reader,
    );
    return _decode(() => NoteRevisions.fromJson(_json(reply) as Json));
  }

  Future<ReaderNote> postNotesNoteRestore({
    required String note,
    required NoteRestore body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.postNotesNoteRestore,
      path: {'note': note},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ReaderNote.fromJson(_json(reply) as Json));
  }

  Future<CardReview> readerGradeCard({
    required CardGrade body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerGradeCard,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => CardReview.fromJson(_json(reply) as Json));
  }

  Future<NotebookPage> readerNotebook({
    int? before,
    String? afterId,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerNotebook,
      query: {'before': ?before?.toString(), 'afterId': ?afterId},
      reader: reader,
    );
    return _decode(() => NotebookPage.fromJson(_json(reply) as Json));
  }

  Future<HighlightPage> readerHighlights({
    String? q,
    String? book,
    String? tag,
    int? from,
    int? to,
    String? cursor,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerHighlights,
      query: {
        'q': ?q,
        'book': ?book,
        'tag': ?tag,
        'from': ?from?.toString(),
        'to': ?to?.toString(),
        'cursor': ?cursor,
      },
      reader: reader,
    );
    return _decode(() => HighlightPage.fromJson(_json(reply) as Json));
  }

  Future<ExportLink> readerHighlightExportLink({
    required HighlightExportRequest body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerHighlightExportLink,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => ExportLink.fromJson(_json(reply) as Json));
  }

  Future<Reply> readerHighlightExport({
    String? format,
    String? q,
    String? book,
    String? tag,
    int? from,
    int? to,
    String? ticket,
    String? reader,
  }) async {
    return api.call(
      Operation.readerHighlightExport,
      query: {
        'format': ?format,
        'q': ?q,
        'book': ?book,
        'tag': ?tag,
        'from': ?from?.toString(),
        'to': ?to?.toString(),
        'ticket': ?ticket,
      },
      reader: reader,
    );
  }

  Future<StudyOperation> readerStudyStatus({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerStudyStatus,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => StudyOperation.fromJson(_json(reply) as Json));
  }

  Future<StudyOperation> readerStudyCancel({
    required String id,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerStudyCancel,
      path: {'id': id},
      reader: reader,
    );
    return _decode(() => StudyOperation.fromJson(_json(reply) as Json));
  }

  Future<AssistantTurnResponse> postAssistantTurns({
    required AssistantTurnRequest body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.postAssistantTurns,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AssistantTurnResponse.fromJson(_json(reply) as Json));
  }

  Future<NoteDrafts> getNoteDrafts({String? reader}) async {
    final reply = await api.call(Operation.getNoteDrafts, reader: reader);
    return _decode(() => NoteDrafts.fromJson(_json(reply) as Json));
  }

  Future<void> deleteNoteDraftsDraft({
    required String draft,
    String? reader,
  }) async {
    await api.call(
      Operation.deleteNoteDraftsDraft,
      path: {'draft': draft},
      reader: reader,
    );
  }

  Future<NotebookHome> readerNotebookHome({String? reader}) async {
    final reply = await api.call(Operation.readerNotebookHome, reader: reader);
    return _decode(() => NotebookHome.fromJson(_json(reply) as Json));
  }

  Future<NotePages> readerNotePages({
    String? q,
    String? book,
    String? kind,
    String? before,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerNotePages,
      query: {'q': ?q, 'book': ?book, 'kind': ?kind, 'before': ?before},
      reader: reader,
    );
    return _decode(() => NotePages.fromJson(_json(reply) as Json));
  }

  Future<NotePageChanged> createNotePage({
    required NotePageInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.createNotePage,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => NotePageChanged.fromJson(_json(reply) as Json));
  }

  Future<NotePage> readerNotePage({
    required String page,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerNotePage,
      path: {'page': page},
      reader: reader,
    );
    return _decode(() => NotePage.fromJson(_json(reply) as Json));
  }

  Future<NotePageChanged> deleteNotePage({
    required String page,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.deleteNotePage,
      path: {'page': page},
      reader: reader,
    );
    return _decode(() => NotePageChanged.fromJson(_json(reply) as Json));
  }

  Future<NotePageHistory> notePageHistory({
    required String page,
    int? before,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.notePageHistory,
      path: {'page': page},
      query: {'before': ?before?.toString()},
      reader: reader,
    );
    return _decode(() => NotePageHistory.fromJson(_json(reply) as Json));
  }

  Future<NotePageChanged> changeNotePage({
    required String page,
    required NotePageEdit body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.changeNotePage,
      path: {'page': page},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => NotePageChanged.fromJson(_json(reply) as Json));
  }

  Future<Reply> notePageMarkdown({required String page, String? reader}) async {
    return api.call(
      Operation.notePageMarkdown,
      path: {'page': page},
      reader: reader,
    );
  }

  Future<NotePageUndone> undoNotePageChange({
    required String change,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.undoNotePageChange,
      path: {'change': change},
      reader: reader,
    );
    return _decode(() => NotePageUndone.fromJson(_json(reply) as Json));
  }

  Future<BookJournal> readerBookJournal({
    required String book,
    String? before,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.readerBookJournal,
      path: {'book': book},
      query: {'before': ?before},
      reader: reader,
    );
    return _decode(() => BookJournal.fromJson(_json(reply) as Json));
  }

  Future<AiTask> putReaderBookOnOnePage({
    required String book,
    required OnePageRequest body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.putReaderBookOnOnePage,
      path: {'book': book},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AiTask.fromJson(_json(reply) as Json));
  }

  Future<NotebookWay> readerNotebookWay({String? reader}) async {
    final reply = await api.call(Operation.readerNotebookWay, reader: reader);
    return _decode(() => NotebookWay.fromJson(_json(reply) as Json));
  }

  Future<NotebookWay> chooseNotebookLayout({
    required NotebookLayoutInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.chooseNotebookLayout,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => NotebookWay.fromJson(_json(reply) as Json));
  }

  Future<NotebookWay> addNoteRule({
    required NoteRuleInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.addNoteRule,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => NotebookWay.fromJson(_json(reply) as Json));
  }

  Future<NotebookWay> changeNoteRule({
    required String rule,
    required NoteRuleInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.changeNoteRule,
      path: {'rule': rule},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => NotebookWay.fromJson(_json(reply) as Json));
  }

  Future<NotebookWay> removeNoteRule({
    required String rule,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.removeNoteRule,
      path: {'rule': rule},
      reader: reader,
    );
    return _decode(() => NotebookWay.fromJson(_json(reply) as Json));
  }

  Future<AiTask> tryNotebookWay({
    required NoteTrialRequest body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.tryNotebookWay,
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => AiTask.fromJson(_json(reply) as Json));
  }

  Future<NotebookWay> leaveNotebookTrial({String? reader}) async {
    final reply = await api.call(Operation.leaveNotebookTrial, reader: reader);
    return _decode(() => NotebookWay.fromJson(_json(reply) as Json));
  }

  Future<NoteTrialKept> keepNotebookTrial({String? reader}) async {
    final reply = await api.call(Operation.keepNotebookTrial, reader: reader);
    return _decode(() => NoteTrialKept.fromJson(_json(reply) as Json));
  }

  Future<PluginViews> pluginViews({
    required String slot,
    String? book,
    String? href,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.pluginViews,
      query: {'slot': slot, 'book': ?book, 'href': ?href},
      reader: reader,
    );
    return _decode(() => PluginViews.fromJson(_json(reply) as Json));
  }

  Future<PluginViewOut> pluginViewAction({
    required String id,
    required String view,
    required ViewActionInput body,
    String? reader,
  }) async {
    final reply = await api.call(
      Operation.pluginViewAction,
      path: {'id': id, 'view': view},
      body: body.toJson(),
      reader: reader,
    );
    return _decode(() => PluginViewOut.fromJson(_json(reply) as Json));
  }

  Future<Reply> pluginEndpointGet({
    required String id,
    required String path,
    String? reader,
  }) async {
    return api.call(
      Operation.pluginEndpointGet,
      path: {'id': id, 'path': path},
      reader: reader,
    );
  }

  Future<Reply> pluginEndpointPost({
    required String id,
    required String path,
    Object? body,
    String? reader,
  }) async {
    return api.call(
      Operation.pluginEndpointPost,
      path: {'id': id, 'path': path},
      body: body,
      reader: reader,
    );
  }

  Future<Reply> pluginEndpointPut({
    required String id,
    required String path,
    Object? body,
    String? reader,
  }) async {
    return api.call(
      Operation.pluginEndpointPut,
      path: {'id': id, 'path': path},
      body: body,
      reader: reader,
    );
  }

  Future<Reply> pluginEndpointDelete({
    required String id,
    required String path,
    String? reader,
  }) async {
    return api.call(
      Operation.pluginEndpointDelete,
      path: {'id': id, 'path': path},
      reader: reader,
    );
  }
}

Object? decodeReply(Operation operation, int status, Object? json) {
  if (status >= 400) return ApiError.fromJson(json as Json);
  return switch ((operation, status)) {
    (Operation.setupStatus, 200) => SetupStatus.fromJson(json as Json),
    (Operation.claimInstallation, 201) => SetupStatus.fromJson(json as Json),
    (Operation.currentOwner, 200) => json,
    (Operation.readerSignInMethods, 200) => ReaderSignIn.fromJson(json as Json),
    (Operation.readerIntelligence, 200) => IntelligenceState.fromJson(
      json as Json,
    ),
    (Operation.changeReaderIntelligence, 200) => IntelligenceState.fromJson(
      json as Json,
    ),
    (Operation.changeBookPrivacy, 200) => BookPrivacy.fromJson(json as Json),
    (Operation.listReaderAiTasks, 200) => AiTasks.fromJson(json as Json),
    (Operation.readReaderAiTask, 200) => AiTask.fromJson(json as Json),
    (Operation.cancelReaderAiTask, 200) => AiTask.fromJson(json as Json),
    (Operation.retryReaderAiTask, 200) => AiTask.fromJson(json as Json),
    (Operation.readerAiModels, 200) => AiModels.fromJson(json as Json),
    (Operation.readerAiModelFavorites, 200) => AiModelFavorites.fromJson(
      json as Json,
    ),
    (Operation.listReaderAiThreads, 200) => AiThreads.fromJson(json as Json),
    (Operation.createReaderAiThread, 200) => AiThread.fromJson(json as Json),
    (Operation.readReaderAiThread, 200) => AiThreadPage.fromJson(json as Json),
    (Operation.changeReaderAiThread, 200) => AiThread.fromJson(json as Json),
    (Operation.sendReaderAiMessage, 200) => AiSendResult.fromJson(json as Json),
    (Operation.stopReaderAiThread, 200) => AiThread.fromJson(json as Json),
    (Operation.readerModelUsage, 200) => [
      for (final e in json as List) ModelReceipt.fromJson(e as Json),
    ],
    (Operation.readerModelReceipt, 200) => ModelReceipt.fromJson(json as Json),
    (Operation.resolveModelReceipt, 200) => ModelReceipt.fromJson(json as Json),
    (Operation.readerAiBookSpace, 200) => AiBookSpace.fromJson(json as Json),
    (Operation.correctReaderAiKnown, 200) => AiKnown.fromJson(json as Json),
    (Operation.readerPreferences, 200) => ReaderPreferences.fromJson(
      json as Json,
    ),
    (Operation.readerChangePreferences, 200) => ReaderPreferences.fromJson(
      json as Json,
    ),
    (Operation.readingStats, 200) => ReadingStats.fromJson(json as Json),
    (Operation.setReadingGoals, 200) => ReadingGoals.fromJson(json as Json),
    (Operation.changeFinish, 200) => FinishDates.fromJson(json as Json),
    (Operation.readerData, 200) => ReaderData.fromJson(json as Json),
    (Operation.readerAiLog, 200) => AiReadLog.fromJson(json as Json),
    (Operation.readerSendFeedback, 201) => FeedbackItem.fromJson(json as Json),
    (Operation.readerShelves, 200) => ReaderShelves.fromJson(json as Json),
    (Operation.createReaderShelf, 200) => ReaderShelf.fromJson(json as Json),
    (Operation.readerShelfInfo, 200) => ReaderShelf.fromJson(json as Json),
    (Operation.updateReaderShelf, 200) => ReaderShelf.fromJson(json as Json),
    (Operation.previewReaderShelf, 200) => ShelfPreview.fromJson(json as Json),
    (Operation.changeReaderShelfBooks, 200) => ReaderShelf.fromJson(
      json as Json,
    ),
    (Operation.addedBooks, 200) => AddedBooks.fromJson(json as Json),
    (Operation.announceBook, 200) => AddedBook.fromJson(json as Json),
    (Operation.addedBook, 200) => AddedBook.fromJson(json as Json),
    (Operation.sendBookPart, 200) => AddedBook.fromJson(json as Json),
    (Operation.shareAddedBook, 200) => AddedBook.fromJson(json as Json),
    (Operation.addedBookDetails, 200) => AddedBookDetails.fromJson(
      json as Json,
    ),
    (Operation.editAddedBookDetail, 200) => AddedBookDetails.fromJson(
      json as Json,
    ),
    (Operation.restoreAddedBookDetail, 200) => AddedBookDetails.fromJson(
      json as Json,
    ),
    (Operation.answerAddedBook, 200) => AddedBook.fromJson(json as Json),
    (Operation.undoAddedBook, 200) => AddedBook.fromJson(json as Json),
    (Operation.searchAddedBook, 200) => AddedBookSearched.fromJson(
      json as Json,
    ),
    (Operation.lookUpAddedBook, 200) => AddedBook.fromJson(json as Json),
    (Operation.leaveAddedBookAsItIs, 200) => AddedBook.fromJson(json as Json),
    (Operation.sharedBook, 200) => SharedBook.fromJson(json as Json),
    (Operation.readerFonts, 200) => ReaderFonts.fromJson(json as Json),
    (Operation.addReaderFont, 200) => ReaderFont.fromJson(json as Json),
    (Operation.renameReaderFont, 200) => ReaderFonts.fromJson(json as Json),
    (Operation.readerExportLink, 200) => ExportLink.fromJson(json as Json),
    (Operation.readerInbox, 200) => Inbox.fromJson(json as Json),
    (Operation.readerBookMarks, 200) => BookMarks.fromJson(json as Json),
    (Operation.readerMarkBook, 200) => BookMarks.fromJson(json as Json),
    (Operation.readerReadingLists, 200) => ReadingLists.fromJson(json as Json),
    (Operation.readerReadingList, 200) => ReadingListDetail.fromJson(
      json as Json,
    ),
    (Operation.readerAddToList, 200) => ReadingLists.fromJson(json as Json),
    (Operation.readerRemoveFromList, 200) => ReadingLists.fromJson(
      json as Json,
    ),
    (Operation.listAiConnections, 200) => AiConnections.fromJson(json as Json),
    (Operation.getVoiceAvailability, 200) => VoiceAvailability.fromJson(
      json as Json,
    ),
    (Operation.disconnectAiProvider, 200) => AiDisconnected.fromJson(
      json as Json,
    ),
    (Operation.getAiConsent, 200) => ConsentTerms.fromJson(json as Json),
    (Operation.allowAiProvider, 200) => SpendConsent.fromJson(json as Json),
    (Operation.beginAiSignIn, 200) => AiSignInStarted.fromJson(json as Json),
    (Operation.aiSignInProgress, 200) => AiSignInProgress.fromJson(
      json as Json,
    ),
    (Operation.completeAiSignIn, 200) => AiAccount.fromJson(json as Json),
    (Operation.startAiHandoff, 200) => AiHandoff.fromJson(json as Json),
    (Operation.redeemAiHandoff, 200) => AiSignInStarted.fromJson(json as Json),
    (Operation.listCredentials, 200) => CredentialList.fromJson(json as Json),
    (Operation.linkCredential, 200) => CredentialStatus.fromJson(json as Json),
    (Operation.libraryAccounts, 200) => LibraryAccounts.fromJson(json as Json),
    (Operation.linkLibraryAccount, 200) => LibraryAccounts.fromJson(
      json as Json,
    ),
    (Operation.unlinkLibraryAccount, 200) => LibraryAccounts.fromJson(
      json as Json,
    ),
    (Operation.pushConfig, 200) => PushConfig.fromJson(json as Json),
    (Operation.readingAppsList, 200) => ReadingAppList.fromJson(json as Json),
    (Operation.readingAppCreate, 201) => ReadingAppCreated.fromJson(
      json as Json,
    ),
    (Operation.automationsList, 200) => AutomationList.fromJson(json as Json),
    (Operation.automationCreate, 201) => AutomationCreated.fromJson(
      json as Json,
    ),
    (Operation.automationChange, 200) => Automation.fromJson(json as Json),
    (Operation.automationDeliveries, 200) => AutomationDeliveries.fromJson(
      json as Json,
    ),
    (Operation.automationTest, 200) => AutomationTestResult.fromJson(
      json as Json,
    ),
    (Operation.automationRetry, 200) => Automation.fromJson(json as Json),
    (Operation.apiKeysList, 200) => ApiKeyList.fromJson(json as Json),
    (Operation.apiKeyCreate, 201) => ApiKeyCreated.fromJson(json as Json),
    (Operation.agentTokensList, 200) => AgentTokenList.fromJson(json as Json),
    (Operation.agentTokenCreate, 201) => AgentTokenCreated.fromJson(
      json as Json,
    ),
    (Operation.agentTokenChange, 200) => AgentToken.fromJson(json as Json),
    (Operation.pushTest, 200) => PushTestResult.fromJson(json as Json),
    (Operation.postMeImport, 200) => ImportReport.fromJson(json as Json),
    (Operation.readerPluginsList, 200) => ReaderPlugins.fromJson(json as Json),
    (Operation.readerPluginChoose, 200) => ReaderPlugin.fromJson(json as Json),
    (Operation.capabilities, 200) => Features.fromJson(json as Json),
    (Operation.listProviders, 200) => [
      for (final e in json as List) ProviderDescriptor.fromJson(e as Json),
    ],
    (Operation.readEditionEnrichments, 200) => EnrichmentProjection.fromJson(
      json as Json,
    ),
    (Operation.editEditionEnrichment, 200) => EnrichmentField.fromJson(
      json as Json,
    ),
    (Operation.readWebSharedPlayback, 200) => SharedSnapshot.fromJson(
      json as Json,
    ),
    (Operation.startSharedPlayback, 200) => SharedSnapshot.fromJson(
      json as Json,
    ),
    (Operation.readWebSharedText, 200) => SharedText.fromJson(json as Json),
    (Operation.commandWebSharedPlayback, 200) => SharedReply.fromJson(
      json as Json,
    ),
    (Operation.shareReadingWord, 200) => DisplayRevision.fromJson(json as Json),
    (Operation.updateDisplayWord, 200) => DisplayRevision.fromJson(
      json as Json,
    ),
    (Operation.exportCheckpointRecovery, 200) =>
      CheckpointRecoveryCode.fromJson(json as Json),
    (Operation.previewCheckpointRecovery, 200) =>
      CheckpointRecoveryPreview.fromJson(json as Json),
    (Operation.restoreCheckpointRecovery, 200) => Checkpoint.fromJson(
      json as Json,
    ),
    (Operation.getPublicationMetadata, 200) => PublicationMetadata.fromJson(
      json as Json,
    ),
    (Operation.exportPublicationMetadata, 200) =>
      PublicationMetadataExport.fromJson(json as Json),
    (Operation.studyNoteHistory, 200) => [
      for (final e in json as List) StudyNoteRevision.fromJson(e as Json),
    ],
    (Operation.changeStudyNote, 200) => StudyNote.fromJson(json as Json),
    (Operation.listStudyNotes, 200) => [
      for (final e in json as List) StudyNote.fromJson(e as Json),
    ],
    (Operation.saveStudyNote, 200) => StudyNote.fromJson(json as Json),
    (Operation.latestStudyJob, 200) => StudyJobStatus.fromJson(json as Json),
    (Operation.readStudyJob, 200) => StudyJobStatus.fromJson(json as Json),
    (Operation.cancelStudyJob, 200) => StudyJobStatus.fromJson(json as Json),
    (Operation.readEvidence, 200) => ReadingEvidence.fromJson(json as Json),
    (Operation.acknowledgeReading, 200) => ReadingAck.fromJson(json as Json),
    (Operation.startReadingWriter, 200) => ReadingWriter.fromJson(json as Json),
    (Operation.getCheckpoint, 200) => Checkpoint.fromJson(json as Json),
    (Operation.saveCheckpoint, 200) => Checkpoint.fromJson(json as Json),
    (Operation.readingManifest, 200) => ReadingManifest.fromJson(json as Json),
    (Operation.originalLink, 200) => ExportLink.fromJson(json as Json),
    (Operation.readerPdfLayout, 200) => PdfLayout.fromJson(json as Json),
    (Operation.readerPdfWords, 200) => PdfWords.fromJson(json as Json),
    (Operation.readBlock, 200) => TextBlock.fromJson(json as Json),
    (Operation.readerChapterMarkup, 200) => ChapterMarkup.fromJson(
      json as Json,
    ),
    (Operation.getEditionsEditionReadRangesReach, 200) => ReadingReach.fromJson(
      json as Json,
    ),
    (Operation.getCompletedChapters, 200) => CompletedChapters.fromJson(
      json as Json,
    ),
    (Operation.completeChapter, 200) => CompletedChapters.fromJson(
      json as Json,
    ),
    (Operation.createMetadataBatch, 202) => MetadataBatchStatus.fromJson(
      json as Json,
    ),
    (Operation.getMetadataBatches, 200) => MetadataBatchList.fromJson(
      json as Json,
    ),
    (Operation.getMetadataBatch, 200) => MetadataBatchStatus.fromJson(
      json as Json,
    ),
    (Operation.getMetadataJob, 200) => MetadataJobSummary.fromJson(
      json as Json,
    ),
    (Operation.cancelMetadataJob, 200) => MetadataJobSummary.fromJson(
      json as Json,
    ),
    (Operation.retryMetadataJob, 200) => MetadataJobSummary.fromJson(
      json as Json,
    ),
    (Operation.listMetadataSchedules, 200) => [
      for (final e in json as List) MetadataScheduleView.fromJson(e as Json),
    ],
    (Operation.createMetadataSchedule, 201) => MetadataScheduleView.fromJson(
      json as Json,
    ),
    (Operation.getMetadataSchedule, 200) => MetadataScheduleView.fromJson(
      json as Json,
    ),
    (Operation.updateMetadataSchedule, 200) => MetadataScheduleView.fromJson(
      json as Json,
    ),
    (Operation.deleteMetadataSchedule, 200) => DeletedScheduleView.fromJson(
      json as Json,
    ),
    (Operation.importMetadataBundle, 200) => MetadataImportSummary.fromJson(
      json as Json,
    ),
    (Operation.choosePassword, 200) => AccountRecoveryCode.fromJson(
      json as Json,
    ),
    (Operation.inviteAccount, 200) => ReaderInvitation.fromJson(json as Json),
    (Operation.enrollAccount, 200) => AccountRecoveryCode.fromJson(
      json as Json,
    ),
    (Operation.finishAccount, 200) => AccountRecoveryCode.fromJson(
      json as Json,
    ),
    (Operation.signInWordPerch, 200) => Reader.fromJson(json as Json),
    (Operation.recoverAccount, 200) => AccountRecoveryCode.fromJson(
      json as Json,
    ),
    (Operation.beginPasskeyRegistration, 200) => PasskeyChallenge.fromJson(
      json as Json,
    ),
    (Operation.beginPasskeySignIn, 200) => PasskeyChallenge.fromJson(
      json as Json,
    ),
    (Operation.signInWithPasskey, 200) => Reader.fromJson(json as Json),
    (Operation.signInMethods, 200) => SignInMethods.fromJson(json as Json),
    (Operation.requestDisplayPairing, 201) => DisplayCode.fromJson(
      json as Json,
    ),
    (Operation.reviewDisplayPairing, 200) => DisplayCandidate.fromJson(
      json as Json,
    ),
    (Operation.exchangeDisplayPairing, 200) => DisplayDevice.fromJson(
      json as Json,
    ),
    (Operation.takeDisplayTurn, 200) => DisplayTurn.fromJson(json as Json),
    (Operation.askForAgentAccess, 201) => AgentOffer.fromJson(json as Json),
    (Operation.exchangeAgentAccess, 200) => ApiKeyCreated.fromJson(
      json as Json,
    ),
    (Operation.reviewAgentAccess, 200) => AgentRequest.fromJson(json as Json),
    (Operation.readTvSharedPlayback, 200) => SharedSnapshot.fromJson(
      json as Json,
    ),
    (Operation.readTvSharedText, 200) => SharedText.fromJson(json as Json),
    (Operation.commandTvSharedPlayback, 200) => SharedReply.fromJson(
      json as Json,
    ),
    (Operation.displayReading, 200) => DisplayReading.fromJson(json as Json),
    (Operation.currentDisplay, 200) => DisplayDevice.fromJson(json as Json),
    (Operation.displayHome, 200) => Home.fromJson(json as Json),
    (Operation.displayBookDetail, 200) => BookDetail.fromJson(json as Json),
    (Operation.displayBook, 200) => ShelfBook.fromJson(json as Json),
    (Operation.displayShelf, 200) => Shelf.fromJson(json as Json),
    (Operation.displayGenres, 200) => Genres.fromJson(json as Json),
    (Operation.displayAuthors, 200) => Authors.fromJson(json as Json),
    (Operation.displaySeries, 200) => SeriesGroups.fromJson(json as Json),
    (Operation.displayJobs, 200) => ServerJobs.fromJson(json as Json),
    (Operation.displaySeriesDetail, 200) => SeriesDetail.fromJson(json as Json),
    (Operation.displayAuthorDetail, 200) => AuthorDetail.fromJson(json as Json),
    (Operation.displaySearch, 200) => SearchResults.fromJson(json as Json),
    (Operation.displayBookmarks, 200) => ReaderBookmarks.fromJson(json as Json),
    (Operation.displayAddBookmark, 201) => ReaderBookmark.fromJson(
      json as Json,
    ),
    (Operation.displayRecapScopes, 200) => RecapScopes.fromJson(json as Json),
    (Operation.displayStudyPrepare, 200) => PreparedStudy.fromJson(
      json as Json,
    ),
    (Operation.displaySaveParagraph, 200) => SavedParagraph.fromJson(
      json as Json,
    ),
    (Operation.displayStudyRestore, 200) => StudyPage.fromJson(json as Json),
    (Operation.displayStudyStatus, 200) => StudyOperation.fromJson(
      json as Json,
    ),
    (Operation.displayStudyCancel, 200) => StudyOperation.fromJson(
      json as Json,
    ),
    (Operation.displayNotebookHome, 200) => NotebookHome.fromJson(json as Json),
    (Operation.displayBookJournal, 200) => BookJournal.fromJson(json as Json),
    (Operation.displayNotePage, 200) => NotePage.fromJson(json as Json),
    (Operation.displayNotePageHistory, 200) => NotePageHistory.fromJson(
      json as Json,
    ),
    (Operation.displayUndoNotePageChange, 200) => NotePageUndone.fromJson(
      json as Json,
    ),
    (Operation.displaySpeech, 200) => SpeechSpeakers.fromJson(json as Json),
    (Operation.displaySpeechVoices, 200) => SpeechVoices.fromJson(json as Json),
    (Operation.displayHighlights, 200) => HighlightPage.fromJson(json as Json),
    (Operation.displayCatchUp, 200) => BookCatchUp.fromJson(json as Json),
    (Operation.displayGradeCard, 200) => CardReview.fromJson(json as Json),
    (Operation.displayNotebook, 200) => NotebookPage.fromJson(json as Json),
    (Operation.displayAsk, 200) => AskAnswer.fromJson(json as Json),
    (Operation.displayIntelligence, 200) => IntelligenceState.fromJson(
      json as Json,
    ),
    (Operation.listDisplayAiTasks, 200) => AiTasks.fromJson(json as Json),
    (Operation.readDisplayAiTask, 200) => AiTask.fromJson(json as Json),
    (Operation.cancelDisplayAiTask, 200) => AiTask.fromJson(json as Json),
    (Operation.displayAiModels, 200) => AiModels.fromJson(json as Json),
    (Operation.displayAiModelFavorites, 200) => AiModelFavorites.fromJson(
      json as Json,
    ),
    (Operation.listDisplayAiThreads, 200) => AiThreads.fromJson(json as Json),
    (Operation.createDisplayAiThread, 200) => AiThread.fromJson(json as Json),
    (Operation.readDisplayAiThread, 200) => AiThreadPage.fromJson(json as Json),
    (Operation.changeDisplayAiThread, 200) => AiThread.fromJson(json as Json),
    (Operation.sendDisplayAiMessage, 200) => AiSendResult.fromJson(
      json as Json,
    ),
    (Operation.stopDisplayAiThread, 200) => AiThread.fromJson(json as Json),
    (Operation.displayPreferences, 200) => ReaderPreferences.fromJson(
      json as Json,
    ),
    (Operation.displayChangePreferences, 200) => ReaderPreferences.fromJson(
      json as Json,
    ),
    (Operation.displayReaderShelves, 200) => ReaderShelves.fromJson(
      json as Json,
    ),
    (Operation.displayReaderShelfInfo, 200) => ReaderShelf.fromJson(
      json as Json,
    ),
    (Operation.displayChangeShelfBooks, 200) => ReaderShelf.fromJson(
      json as Json,
    ),
    (Operation.displayReaderFonts, 200) => ReaderFonts.fromJson(json as Json),
    (Operation.displayReadingStats, 200) => ReadingStats.fromJson(json as Json),
    (Operation.displayData, 200) => ReaderData.fromJson(json as Json),
    (Operation.displayAiLog, 200) => AiReadLog.fromJson(json as Json),
    (Operation.displaySendFeedback, 201) => FeedbackItem.fromJson(json as Json),
    (Operation.displayInbox, 200) => Inbox.fromJson(json as Json),
    (Operation.displayBookMarks, 200) => BookMarks.fromJson(json as Json),
    (Operation.displayMarkBook, 200) => BookMarks.fromJson(json as Json),
    (Operation.displayMusic, 200) => MusicSources.fromJson(json as Json),
    (Operation.displayMusicItems, 200) => MusicPage.fromJson(json as Json),
    (Operation.displayMusicItem, 200) => MusicItem.fromJson(json as Json),
    (Operation.displayMusicPlayer, 200) => MusicPlaying.fromJson(json as Json),
    (Operation.displayCommandMusicPlayer, 200) => MusicPlaying.fromJson(
      json as Json,
    ),
    (Operation.displayMusicDestinations, 200) => MusicDestinations.fromJson(
      json as Json,
    ),
    (Operation.displayBookMusic, 200) => BookMusic.fromJson(json as Json),
    (Operation.displaySetBookMusic, 200) => BookMusic.fromJson(json as Json),
    (Operation.displayFollowBookMusic, 200) => MusicFollowed.fromJson(
      json as Json,
    ),
    (Operation.displayAudiobooks, 200) => AudiobookList.fromJson(json as Json),
    (Operation.displayAudiobook, 200) => AudiobookDetails.fromJson(
      json as Json,
    ),
    (Operation.displayAudiobookPlace, 200) => AudiobookPlace.fromJson(
      json as Json,
    ),
    (Operation.displaySaveAudiobookPlace, 200) =>
      DisplayAudiobookPlaceSaved.fromJson(json as Json),
    (Operation.displayChapterPeople, 200) => ChapterPeople.fromJson(
      json as Json,
    ),
    (Operation.displayXray, 200) => XrayIndex.fromJson(json as Json),
    (Operation.displayXrayPerson, 200) => XrayPerson.fromJson(json as Json),
    (Operation.displayRequestXrayDescription, 200) => XrayPerson.fromJson(
      json as Json,
    ),
    (Operation.displayReadingLists, 200) => ReadingLists.fromJson(json as Json),
    (Operation.displayReadingList, 200) => ReadingListDetail.fromJson(
      json as Json,
    ),
    (Operation.listDisplayCredentials, 200) => CredentialList.fromJson(
      json as Json,
    ),
    (Operation.displayNextIssue, 200) => NextIssue.fromJson(json as Json),
    (Operation.displayBookNotes, 200) => ReaderNotes.fromJson(json as Json),
    (Operation.postDisplayBooksIdNotes, 201) => ReaderNote.fromJson(
      json as Json,
    ),
    (Operation.postDisplayBooksIdNoteDrafts, 201) => NoteDraft.fromJson(
      json as Json,
    ),
    (Operation.postDisplayBooksIdReadToPlace, 200) => ReadingReach.fromJson(
      json as Json,
    ),
    (Operation.postDisplayBooksIdOpen, 200) => DisplayBookOpen.fromJson(
      json as Json,
    ),
    (Operation.getDisplayEditionsEditionSection, 200) =>
      DisplaySectionContent.fromJson(json as Json),
    (Operation.putDisplayEditionsEditionProgress, 200) =>
      DisplaySaveReply.fromJson(json as Json),
    (Operation.getDisplayEditionsEditionProgress, 200) => Checkpoint.fromJson(
      json as Json,
    ),
    (Operation.getDisplayEditionsEditionReadRangesReach, 200) =>
      ReadingReach.fromJson(json as Json),
    (Operation.postDisplayEditionsEditionReadRanges, 200) =>
      ReadingAck.fromJson(json as Json),
    (Operation.postDisplayEditionsEditionReadRangesWriter, 200) =>
      ReadingWriter.fromJson(json as Json),
    (Operation.putDisplayNow, 200) => DisplayNowReply.fromJson(json as Json),
    (Operation.getDisplayPhone, 200) => DisplayPhone.fromJson(json as Json),
    (Operation.getDisplayCommands, 200) => DisplayWaiting.fromJson(
      json as Json,
    ),
    (Operation.getDisplayCompletedChapters, 200) => CompletedChapters.fromJson(
      json as Json,
    ),
    (Operation.displayCompleteChapter, 200) => CompletedChapters.fromJson(
      json as Json,
    ),
    (Operation.displayChapterDebrief, 200) => ChapterDebrief.fromJson(
      json as Json,
    ),
    (Operation.displayPdfLayout, 200) => PdfLayout.fromJson(json as Json),
    (Operation.displayPdfWords, 200) => PdfWords.fromJson(json as Json),
    (Operation.displayReaderChapterMarkup, 200) => ChapterMarkup.fromJson(
      json as Json,
    ),
    (Operation.listDisplays, 200) => DisplayDevices.fromJson(json),
    (Operation.getDevicesNow, 200) => RemoteScreens.fromJson(json as Json),
    (Operation.getDevicesIdNow, 200) => RemoteNow.fromJson(json as Json),
    (Operation.readerDiagnostics, 200) => ReaderDiagnostics.fromJson(
      json as Json,
    ),
    (Operation.reportDiagnostics, 200) => DeviceReportsTaken.fromJson(
      json as Json,
    ),
    (Operation.displayReportDiagnostics, 200) => DeviceReportsTaken.fromJson(
      json as Json,
    ),
    (Operation.startDevelopmentMode, 200) => ReaderDiagnostics.fromJson(
      json as Json,
    ),
    (Operation.endDevelopmentMode, 200) => ReaderDiagnostics.fromJson(
      json as Json,
    ),
    (Operation.serverDiagnostics, 200) => ServerDiagnostics.fromJson(
      json as Json,
    ),
    (Operation.serverProblem, 200) => ServerProblemDetail.fromJson(
      json as Json,
    ),
    (Operation.setTelemetryCollector, 200) => ServerDiagnostics.fromJson(
      json as Json,
    ),
    (Operation.removeTelemetryCollector, 200) => ServerDiagnostics.fromJson(
      json as Json,
    ),
    (Operation.sessionState, 200) => SessionState.fromJson(json as Json),
    (Operation.listMyDevices, 200) => SignedInDevices.fromJson(json as Json),
    (Operation.testMyDevice, 200) => PushTestResult.fromJson(json as Json),
    (Operation.adminReaderDevices, 200) => HouseholdDevices.fromJson(
      json as Json,
    ),
    (Operation.adminAccess, 200) => AdminAccess.fromJson(json as Json),
    (Operation.createAdminAccount, 200) => AdminAccountCreated.fromJson(
      json as Json,
    ),
    (Operation.openAdmin, 200) => AdminDeviceSecret.fromJson(json as Json),
    (Operation.adminPasskeyChallenge, 200) => PasskeyChallenge.fromJson(
      json as Json,
    ),
    (Operation.openAdminWithPasskey, 200) => AdminDeviceSecret.fromJson(
      json as Json,
    ),
    (Operation.askForAdmin, 200) => AdminApproval.fromJson(json as Json),
    (Operation.finishAdminRequest, 200) => AdminDeviceSecret.fromJson(
      json as Json,
    ),
    (Operation.adminRequests, 200) => AdminApprovalRequests.fromJson(
      json as Json,
    ),
    (Operation.linkAdminAccount, 200) => AdminDeviceSecret.fromJson(
      json as Json,
    ),
    (Operation.adminTrustedDevices, 200) => TrustedAdminDevices.fromJson(
      json as Json,
    ),
    (Operation.readerCapabilities, 200) => ReaderCapabilities.fromJson(
      json as Json,
    ),
    (Operation.readerShelf, 200) => Shelf.fromJson(json as Json),
    (Operation.bookDetail, 200) => ShelfBook.fromJson(json as Json),
    (Operation.prepareBook, 200) => ReadingCopy.fromJson(json as Json),
    (Operation.readerBookDetail, 200) => BookDetail.fromJson(json as Json),
    (Operation.readerNextIssue, 200) => NextIssue.fromJson(json as Json),
    (Operation.readerBookNotes, 200) => ReaderNotes.fromJson(json as Json),
    (Operation.readerAddNote, 201) => ReaderNote.fromJson(json as Json),
    (Operation.readerBookLoans, 200) => BookLoans.fromJson(json as Json),
    (Operation.readerLendBook, 201) => BookLoans.fromJson(json as Json),
    (Operation.chooseOwnCover, 200) => BookOwnCover.fromJson(json as Json),
    (Operation.takeBackOwnCover, 200) => BookOwnCover.fromJson(json as Json),
    (Operation.chooseDrawnCover, 200) => BookOwnCover.fromJson(json as Json),
    (Operation.bookDetails, 200) => AddedBookDetails.fromJson(json as Json),
    (Operation.editBookDetail, 200) => AddedBookDetails.fromJson(json as Json),
    (Operation.restoreBookDetail, 200) => AddedBookDetails.fromJson(
      json as Json,
    ),
    (Operation.readerBookmarks, 200) => ReaderBookmarks.fromJson(json as Json),
    (Operation.readerAddBookmark, 201) => ReaderBookmark.fromJson(json as Json),
    (Operation.readerRecapScopes, 200) => RecapScopes.fromJson(json as Json),
    (Operation.readerCatchUp, 200) => BookCatchUp.fromJson(json as Json),
    (Operation.readerStudyPrepare, 200) => PreparedStudy.fromJson(json as Json),
    (Operation.readerSaveParagraph, 200) => SavedParagraph.fromJson(
      json as Json,
    ),
    (Operation.readerStudyRestore, 200) => StudyPage.fromJson(json as Json),
    (Operation.readerAsk, 200) => AskAnswer.fromJson(json as Json),
    (Operation.readerWord, 200) => WordLookup.fromJson(json as Json),
    (Operation.readerChapterPeople, 200) => ChapterPeople.fromJson(
      json as Json,
    ),
    (Operation.readerXray, 200) => XrayIndex.fromJson(json as Json),
    (Operation.readerXrayPerson, 200) => XrayPerson.fromJson(json as Json),
    (Operation.readerRequestXrayDescription, 200) => XrayPerson.fromJson(
      json as Json,
    ),
    (Operation.postBooksIdReadToPlace, 200) => ReadingReach.fromJson(
      json as Json,
    ),
    (Operation.getBooksIdDebrief, 200) => ChapterDebrief.fromJson(json as Json),
    (Operation.getBooksIdNotesReview, 200) => NoteReviews.fromJson(
      json as Json,
    ),
    (Operation.bookMetadataSuggestions, 200) => Suggestions.fromJson(
      json as Json,
    ),
    (Operation.readerTestMe, 200) => TestRound.fromJson(json as Json),
    (Operation.displayTestMe, 200) => TestRound.fromJson(json as Json),
    (Operation.readerChapterQuestion, 200) => ChapterQuestions.fromJson(
      json as Json,
    ),
    (Operation.adminIntelligence, 200) => [
      for (final e in json as List) ModelOption.fromJson(e as Json),
    ],
    (Operation.listProviderGrants, 200) => [
      for (final e in json as List) LocalProviderGrant.fromJson(e as Json),
    ],
    (Operation.changeProviderGrant, 200) => LocalProviderGrant.fromJson(
      json as Json,
    ),
    (Operation.previewSourceReplacement, 200) =>
      SourceReplacementPreview.fromJson(json as Json),
    (Operation.activateSourceReplacement, 200) =>
      SourceReplacementResult.fromJson(json as Json),
    (Operation.setupProgress, 200) => SetupProgress.fromJson(json as Json),
    (Operation.changeSetup, 200) => SetupProgress.fromJson(json as Json),
    (Operation.connectKavita, 200) => LibraryConfigured.fromJson(json as Json),
    (Operation.adminApiKeysList, 200) => ApiKeyList.fromJson(json as Json),
    (Operation.adminApiKeyCreate, 201) => ApiKeyCreated.fromJson(json as Json),
    (Operation.adminJobs, 200) => ServerJobs.fromJson(json as Json),
    (Operation.startBackupJob, 200) => ServerJobs.fromJson(json as Json),
    (Operation.controlJob, 200) => ServerJobs.fromJson(json as Json),
    (Operation.serverBackups, 200) => ServerBackups.fromJson(json as Json),
    (Operation.serverBackupEffects, 200) => BackupEffects.fromJson(
      json as Json,
    ),
    (Operation.deleteServerBackup, 200) => ServerBackups.fromJson(json as Json),
    (Operation.restoreServerBackup, 202) => ServerBackups.fromJson(
      json as Json,
    ),
    (Operation.serverGlance, 200) => ServerGlance.fromJson(json as Json),
    (Operation.serverAlerts, 200) => ServerAlerts.fromJson(json as Json),
    (Operation.snoozeServerAlert, 200) => ServerAlerts.fromJson(json as Json),
    (Operation.serverAddress, 200) => ServerAddress.fromJson(json as Json),
    (Operation.chooseServerAddress, 200) => ServerAddress.fromJson(
      json as Json,
    ),
    (Operation.serverUpdate, 200) => ServerUpdate.fromJson(json as Json),
    (Operation.startServerUpdate, 202) => ServerUpdate.fromJson(json as Json),
    (Operation.goBackServer, 202) => ServerUpdate.fromJson(json as Json),
    (Operation.chooseAutomaticUpdates, 200) => ServerUpdate.fromJson(
      json as Json,
    ),
    (Operation.setBackupStorage, 200) => BackupStorageSaved.fromJson(
      json as Json,
    ),
    (Operation.deleteBackupStorage, 200) => ServerBackups.fromJson(
      json as Json,
    ),
    (Operation.renewRecoveryKey, 200) => BackupStorageSaved.fromJson(
      json as Json,
    ),
    (Operation.confirmRecoveryKey, 200) => ServerBackups.fromJson(json as Json),
    (Operation.copyBackupNow, 202) => ServerBackups.fromJson(json as Json),
    (Operation.findBackupCopies, 200) => BackupCopies.fromJson(json as Json),
    (Operation.restoreBackupCopy, 202) => ServerBackups.fromJson(json as Json),
    (Operation.adminOverview, 200) => AdminOverview.fromJson(json as Json),
    (Operation.adminAgentRuntime, 200) => AgentRuntimeStatus.fromJson(
      json as Json,
    ),
    (Operation.adminRollBackAgentImage, 200) => json,
    (Operation.adminSetAgentRecipeRegistry, 200) => AgentRecipes.fromJson(
      json as Json,
    ),
    (Operation.adminForgetAgentRecipeRegistry, 200) => AgentRecipes.fromJson(
      json as Json,
    ),
    (Operation.adminApproveAgentDownload, 200) => AgentRecipes.fromJson(
      json as Json,
    ),
    (Operation.adminReaders, 200) => AdminReaders.fromJson(json as Json),
    (Operation.adminIntelligenceUsage, 200) => [
      for (final e in json as List) ReaderUsage.fromJson(e as Json),
    ],
    (Operation.adminReaderPermissions, 200) => ReaderPermissionsPage.fromJson(
      json as Json,
    ),
    (Operation.changeAdminReaderPermissions, 200) =>
      ReaderPermissionsPage.fromJson(json as Json),
    (Operation.useGroupPermissions, 200) => ReaderPermissionsPage.fromJson(
      json as Json,
    ),
    (Operation.changeReaderRole, 200) => AdminReaders.fromJson(json as Json),
    (Operation.unlinkReaderProviderAccount, 200) =>
      ReaderPermissionsPage.fromJson(json as Json),
    (Operation.adminSignIn, 200) => IdentitySetup.fromJson(json as Json),
    (Operation.setAdminSignIn, 200) => IdentitySetup.fromJson(json as Json),
    (Operation.removeAdminSignIn, 200) => IdentitySetup.fromJson(json as Json),
    (Operation.setGroupPermissions, 200) => IdentitySetup.fromJson(
      json as Json,
    ),
    (Operation.adminFolders, 200) => [
      for (final e in json as List) FolderSource.fromJson(e as Json),
    ],
    (Operation.folderInbox, 200) => [
      for (final e in json as List) FolderUpload.fromJson(e as Json),
    ],
    (Operation.folderUpload, 200) => FolderDone.fromJson(json as Json),
    (Operation.folderFile, 200) => FolderDone.fromJson(json as Json),
    (Operation.folderScan, 200) => FolderScan.fromJson(json as Json),
    (Operation.folderEntries, 200) => [
      for (final e in json as List) FolderEntry.fromJson(e as Json),
    ],
    (Operation.folderCorrect, 200) => FolderDone.fromJson(json as Json),
    (Operation.adminHome, 200) => AdminHome.fromJson(json as Json),
    (Operation.updateAdminHome, 200) => AdminHome.fromJson(json as Json),
    (Operation.addAdminHomeDate, 200) => AdminHome.fromJson(json as Json),
    (Operation.changeAdminHomeDate, 200) => AdminHome.fromJson(json as Json),
    (Operation.removeAdminHomeDate, 200) => AdminHome.fromJson(json as Json),
    (Operation.adminLibraries, 200) => AdminLibraries.fromJson(json as Json),
    (Operation.adminLibraryAdd, 201) => AdminLibraries.fromJson(json as Json),
    (Operation.adminLibraryOrder, 200) => AdminLibraries.fromJson(json as Json),
    (Operation.adminLibraryEnable, 200) => AdminLibraries.fromJson(
      json as Json,
    ),
    (Operation.adminLibraryRemove, 200) => AdminLibraries.fromJson(
      json as Json,
    ),
    (Operation.adminSettings, 200) => ServerSettings.fromJson(json as Json),
    (Operation.updateAdminSettings, 200) => ServerSettings.fromJson(
      json as Json,
    ),
    (Operation.adminAuthor, 200) => AdminAuthor.fromJson(json as Json),
    (Operation.adminAuthorBiographyReplace, 200) => AdminAuthor.fromJson(
      json as Json,
    ),
    (Operation.adminAuthorBiographyRemove, 200) => AdminAuthor.fromJson(
      json as Json,
    ),
    (Operation.adminAuthorBiographyFound, 200) => AdminAuthor.fromJson(
      json as Json,
    ),
    (Operation.adminAuthorPortraitReplace, 200) => AdminAuthor.fromJson(
      json as Json,
    ),
    (Operation.adminAuthorPortraitRemove, 200) => AdminAuthor.fromJson(
      json as Json,
    ),
    (Operation.adminAuthorPortraitFound, 200) => AdminAuthor.fromJson(
      json as Json,
    ),
    (Operation.adminSources, 200) => OutsideSources.fromJson(json as Json),
    (Operation.adminSourceSwitch, 200) => OutsideSources.fromJson(json as Json),
    (Operation.adminSourcesOrder, 200) => OutsideSources.fromJson(json as Json),
    (Operation.adminTidy, 200) => AdminTidy.fromJson(json as Json),
    (Operation.adminTidyJoin, 200) => AdminTidy.fromJson(json as Json),
    (Operation.adminTidyKeepApart, 200) => AdminTidy.fromJson(json as Json),
    (Operation.adminTidyUndo, 200) => AdminTidy.fromJson(json as Json),
    (Operation.getCorrectedChapters, 200) => CorrectedChapters.fromJson(
      json as Json,
    ),
    (Operation.correctChapter, 200) => CorrectedChapters.fromJson(json as Json),
    (Operation.listAdminAiTasks, 200) => AdminAiTasks.fromJson(json as Json),
    (Operation.cancelAdminAiTask, 200) => AiTask.fromJson(json as Json),
    (Operation.adminFeedback, 200) => FeedbackList.fromJson(json as Json),
    (Operation.workMatches, 200) => WorkMatches.fromJson(json as Json),
    (Operation.splitWorkCopy, 200) => WorkSplit.fromJson(json as Json),
    (Operation.getAdminCuratorGrants, 200) => [
      for (final e in json as List) CuratorGrant.fromJson(e as Json),
    ],
    (Operation.putAdminCuratorGrantsId, 200) => CuratorGrant.fromJson(
      json as Json,
    ),
    (Operation.getAdminMetadataJobs, 200) => AdminMetadataJobs.fromJson(
      json as Json,
    ),
    (Operation.postAdminMetadataJobsIdCancel, 200) =>
      MetadataJobSummary.fromJson(json as Json),
    (Operation.postAdminMetadataJobsIdRetry, 200) =>
      MetadataJobSummary.fromJson(json as Json),
    (Operation.getAdminPlugins, 200) => PluginList.fromJson(json as Json),
    (Operation.adminInstallPlugin, 201) => PluginInfo.fromJson(json as Json),
    (Operation.setPluginDeveloper, 200) => PluginList.fromJson(json as Json),
    (Operation.pluginRegistriesList, 200) => PluginRegistryList.fromJson(
      json as Json,
    ),
    (Operation.pluginRegistryAdd, 201) => PluginRegistry.fromJson(json as Json),
    (Operation.pluginRegistryListing, 200) => PluginRegistryListing.fromJson(
      json as Json,
    ),
    (Operation.pluginRegistryInstall, 201) => PluginInfo.fromJson(json as Json),
    (Operation.adminPluginApprove, 200) => PluginInfo.fromJson(json as Json),
    (Operation.adminPluginEnable, 200) => PluginInfo.fromJson(json as Json),
    (Operation.adminPluginDisable, 200) => PluginInfo.fromJson(json as Json),
    (Operation.adminPluginSettings, 200) => PluginInfo.fromJson(json as Json),
    (Operation.getAdminPluginFolders, 200) => PluginFolders.fromJson(
      json as Json,
    ),
    (Operation.addAdminPluginFolder, 200) => PluginFolders.fromJson(
      json as Json,
    ),
    (Operation.removeAdminPluginFolder, 200) => PluginFolders.fromJson(
      json as Json,
    ),
    (Operation.getMarketplace, 200) => Marketplace.fromJson(json as Json),
    (Operation.getMarketplaceItem, 202) => MarketplaceItem.fromJson(
      json as Json,
    ),
    (Operation.cancelMarketplaceItem, 200) => MarketplaceItem.fromJson(
      json as Json,
    ),
    (Operation.getPluginUpdates, 200) => PluginUpdates.fromJson(json as Json),
    (Operation.setPluginUpdates, 200) => PluginUpdates.fromJson(json as Json),
    (Operation.updateAllPlugins, 202) => PluginUpdatesStarted.fromJson(
      json as Json,
    ),
    (Operation.updatePlugin, 202) => PluginUpdates.fromJson(json as Json),
    (Operation.postponePluginUpdate, 200) => PluginUpdates.fromJson(
      json as Json,
    ),
    (Operation.goBackPluginUpdate, 200) => PluginUpdates.fromJson(json as Json),
    (Operation.readerHome, 200) => Home.fromJson(json as Json),
    (Operation.readerAuthors, 200) => Authors.fromJson(json as Json),
    (Operation.readerAuthorDetail, 200) => AuthorDetail.fromJson(json as Json),
    (Operation.readerGenres, 200) => Genres.fromJson(json as Json),
    (Operation.readerSeries, 200) => SeriesGroups.fromJson(json as Json),
    (Operation.readerSeriesDetail, 200) => SeriesDetail.fromJson(json as Json),
    (Operation.showcase, 200) => Showcase.fromJson(json as Json),
    (Operation.getAdminSpeech, 200) => SpeechService.fromJson(json as Json),
    (Operation.setAdminSpeech, 200) => SpeechService.fromJson(json as Json),
    (Operation.getMeSpeech, 200) => SpeechSpeakers.fromJson(json as Json),
    (Operation.setMeSpeechSpeaker, 200) => SpeechSpeakers.fromJson(
      json as Json,
    ),
    (Operation.getMeSpeechVoices, 200) => SpeechVoices.fromJson(json as Json),
    (Operation.getAdminMusic, 200) => AdminMusic.fromJson(json as Json),
    (Operation.setAdminMusicReaders, 200) => AdminMusic.fromJson(json as Json),
    (Operation.getMeMusic, 200) => MusicSources.fromJson(json as Json),
    (Operation.getMeMusicItems, 200) => MusicPage.fromJson(json as Json),
    (Operation.getMeMusicItem, 200) => MusicItem.fromJson(json as Json),
    (Operation.getMeMusicPlayer, 200) => MusicPlaying.fromJson(json as Json),
    (Operation.commandMeMusicPlayer, 200) => MusicPlaying.fromJson(
      json as Json,
    ),
    (Operation.getMeMusicDestinations, 200) => MusicDestinations.fromJson(
      json as Json,
    ),
    (Operation.chooseMeMusicDestination, 200) => MusicDestinations.fromJson(
      json as Json,
    ),
    (Operation.leaveMeMusicDestination, 200) => MusicDestinations.fromJson(
      json as Json,
    ),
    (Operation.getMeBookMusic, 200) => BookMusic.fromJson(json as Json),
    (Operation.setMeBookMusic, 200) => BookMusic.fromJson(json as Json),
    (Operation.followMeBookMusic, 200) => MusicFollowed.fromJson(json as Json),
    (Operation.getAudiobooks, 200) => AudiobookList.fromJson(json as Json),
    (Operation.getAudiobook, 200) => AudiobookDetails.fromJson(json as Json),
    (Operation.getAudiobookPlace, 200) => AudiobookPlace.fromJson(json as Json),
    (Operation.saveAudiobookPlace, 200) => AudiobookPlace.fromJson(
      json as Json,
    ),
    (Operation.adminScreenLinks, 200) => ScreenLinks.fromJson(json as Json),
    (Operation.adminScreenLinkAdd, 200) => ScreenLinks.fromJson(json as Json),
    (Operation.adminScreenLinkChange, 200) => ScreenLinks.fromJson(
      json as Json,
    ),
    (Operation.adminScreenLinkRemove, 200) => ScreenLinks.fromJson(
      json as Json,
    ),
    (Operation.adminScreenFilms, 200) => ScreenFilms.fromJson(json as Json),
    (Operation.getBookScreen, 200) => BookScreen.fromJson(json as Json),
    (Operation.displayBookScreen, 200) => BookScreen.fromJson(json as Json),
    (Operation.displayTrailers, 200) => BookTrailers.fromJson(json as Json),
    (Operation.getAdminVideo, 200) => AdminVideo.fromJson(json as Json),
    (Operation.setAdminVideoReaders, 200) => AdminVideo.fromJson(json as Json),
    (Operation.getVideo, 200) => VideoShelf.fromJson(json as Json),
    (Operation.getVideoContinue, 200) => VideoCards.fromJson(json as Json),
    (Operation.getVideoWork, 200) => VideoWork.fromJson(json as Json),
    (Operation.playVideo, 200) => VideoPlay.fromJson(json as Json),
    (Operation.getVideoHistory, 200) => VideoHistory.fromJson(json as Json),
    (Operation.playSubtitles, 200) => VideoSubtitles.fromJson(json as Json),
    (Operation.displayVideo, 200) => VideoShelf.fromJson(json as Json),
    (Operation.displayVideoContinue, 200) => VideoCards.fromJson(json as Json),
    (Operation.displayVideoWork, 200) => VideoWork.fromJson(json as Json),
    (Operation.displayVideoPlay, 200) => VideoPlay.fromJson(json as Json),
    (Operation.getAdminVoice, 200) => VoiceService.fromJson(json as Json),
    (Operation.setAdminVoice, 200) => VoiceService.fromJson(json as Json),
    (Operation.setAdminVoiceFirst, 200) => VoiceService.fromJson(json as Json),
    (Operation.setAdminOwnerVoice, 200) => VoiceService.fromJson(json as Json),
    (Operation.testAdminVoice, 200) => VoiceTest.fromJson(json as Json),
    (Operation.getMeVoiceAgents, 200) => VoiceAgents.fromJson(json as Json),
    (Operation.setMeVoiceAgent, 200) => VoiceAgents.fromJson(json as Json),
    (Operation.getMeVoiceAction, 200) => VoiceReceipt.fromJson(json as Json),
    (Operation.undoMeVoiceAction, 200) => VoiceReceipt.fromJson(json as Json),
    (Operation.release, 200) => ServerRelease.fromJson(json as Json),
    (Operation.readerJobs, 200) => ServerJobs.fromJson(json as Json),
    (Operation.readerSearch, 200) => SearchResults.fromJson(json as Json),
    (Operation.readerRenewLoan, 200) => BorrowedLoan.fromJson(json as Json),
    (Operation.readerChangeNote, 200) => ReaderNote.fromJson(json as Json),
    (Operation.getNotesSearch, 200) => [
      for (final e in json as List) NoteSearchHit.fromJson(e as Json),
    ],
    (Operation.postNotesNotePlace, 200) => ReaderNote.fromJson(json as Json),
    (Operation.getNotesSuggestions, 200) => NoteSuggestions.fromJson(
      json as Json,
    ),
    (Operation.postNotesSuggestionsAccept, 200) => SuggestionsAccepted.fromJson(
      json as Json,
    ),
    (Operation.getNotesNoteRevisions, 200) => NoteRevisions.fromJson(
      json as Json,
    ),
    (Operation.postNotesNoteRestore, 200) => ReaderNote.fromJson(json as Json),
    (Operation.readerGradeCard, 200) => CardReview.fromJson(json as Json),
    (Operation.readerNotebook, 200) => NotebookPage.fromJson(json as Json),
    (Operation.readerHighlights, 200) => HighlightPage.fromJson(json as Json),
    (Operation.readerHighlightExportLink, 200) => ExportLink.fromJson(
      json as Json,
    ),
    (Operation.readerStudyStatus, 200) => StudyOperation.fromJson(json as Json),
    (Operation.readerStudyCancel, 200) => StudyOperation.fromJson(json as Json),
    (Operation.postAssistantTurns, 200) => AssistantTurnResponse.fromJson(
      json as Json,
    ),
    (Operation.getNoteDrafts, 200) => NoteDrafts.fromJson(json as Json),
    (Operation.readerNotebookHome, 200) => NotebookHome.fromJson(json as Json),
    (Operation.readerNotePages, 200) => NotePages.fromJson(json as Json),
    (Operation.createNotePage, 201) => NotePageChanged.fromJson(json as Json),
    (Operation.readerNotePage, 200) => NotePage.fromJson(json as Json),
    (Operation.deleteNotePage, 200) => NotePageChanged.fromJson(json as Json),
    (Operation.notePageHistory, 200) => NotePageHistory.fromJson(json as Json),
    (Operation.changeNotePage, 200) => NotePageChanged.fromJson(json as Json),
    (Operation.undoNotePageChange, 200) => NotePageUndone.fromJson(
      json as Json,
    ),
    (Operation.readerBookJournal, 200) => BookJournal.fromJson(json as Json),
    (Operation.putReaderBookOnOnePage, 200) => AiTask.fromJson(json as Json),
    (Operation.readerNotebookWay, 200) => NotebookWay.fromJson(json as Json),
    (Operation.chooseNotebookLayout, 200) => NotebookWay.fromJson(json as Json),
    (Operation.addNoteRule, 201) => NotebookWay.fromJson(json as Json),
    (Operation.changeNoteRule, 200) => NotebookWay.fromJson(json as Json),
    (Operation.removeNoteRule, 200) => NotebookWay.fromJson(json as Json),
    (Operation.tryNotebookWay, 200) => AiTask.fromJson(json as Json),
    (Operation.leaveNotebookTrial, 200) => NotebookWay.fromJson(json as Json),
    (Operation.keepNotebookTrial, 200) => NoteTrialKept.fromJson(json as Json),
    (Operation.pluginViews, 200) => PluginViews.fromJson(json as Json),
    (Operation.pluginViewAction, 200) => PluginViewOut.fromJson(json as Json),
    (Operation.pluginEndpointGet, 200) => json,
    (Operation.pluginEndpointPost, 200) => json,
    (Operation.pluginEndpointPut, 200) => json,
    (Operation.pluginEndpointDelete, 200) => json,
    _ => json,
  };
}

Object? decodeStreamLine(Operation operation, Object? json) =>
    switch (operation) {
      Operation.followReaderAiTasks => AiTaskEvent.fromJson(json as Json),
      Operation.displayStudyRun => StudyPage.fromJson(json as Json),
      Operation.displayAskCatchUp => BookCatchUp.fromJson(json as Json),
      Operation.displayStudy => StudyPage.fromJson(json as Json),
      Operation.followDisplayAiTasks => AiTaskEvent.fromJson(json as Json),
      Operation.readerAskCatchUp => BookCatchUp.fromJson(json as Json),
      Operation.readerStudyRun => StudyPage.fromJson(json as Json),
      Operation.readerStudy => StudyPage.fromJson(json as Json),
      Operation.readerJudgeTestMe => TestJudged.fromJson(json as Json),
      Operation.displayJudgeTestMe => TestJudged.fromJson(json as Json),
      _ => throw FormatException('No JSON lines from $operation'),
    };
