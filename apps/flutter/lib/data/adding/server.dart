import 'dart:typed_data';

import '../../domain/arrival.dart';
import '../../domain/book_facts.dart';
import '../../domain/record_search.dart';
import '../api.dart';
import '../api/calls.g.dart';
import '../api/models.g.dart';
import '../reading_models.dart';
import 'door.dart';

class ServerAdding implements AddingDoor {
  ServerAdding(Api api, String reader)
    : _calls = ApiCalls(api),
      _models = ReadingModels(api, reader);
  final ApiCalls _calls;
  final ReadingModels _models;

  @override
  Future<AddingShelf> list() async {
    final shelf = await _calls.addedBooks();
    return AddingShelf(
      [for (final item in shelf.items) arrivalOf(item)],
      limits: AddingLimits(
        bytes: shelf.limits.bytes,
        part: shelf.limits.part,
        formats: shelf.limits.formats,
      ),
      mayAdd: shelf.mayAdd,
      mayLookUp: shelf.mayLookUp ?? false,
    );
  }

  @override
  Future<Arrival> announce(String key, String name, int bytes) async =>
      arrivalOf(
        await _calls.announceBook(
          body: AddedBookInput(key: key, name_: name, bytes: bytes),
        ),
      );

  @override
  Future<Arrival> send(String id, int from, Uint8List bytes) async =>
      arrivalOf(await _calls.sendBookPart(id: id, from: from, bytes: bytes));

  @override
  Future<Arrival> read(String id) async =>
      arrivalOf(await _calls.addedBook(id: id));

  @override
  Future<Arrival> show(String id, {required bool everyone}) async => arrivalOf(
    await _calls.shareAddedBook(
      id: id,
      body: AddedBookAudienceInput(
        audience: everyone
            ? AddedBookAudience.everyone
            : AddedBookAudience.private,
      ),
    ),
  );

  @override
  Future<void> remove(String id) => _calls.removeAddedBook(id: id);

  @override
  Future<Arrival> answer(
    String id,
    String question, {
    String? candidate,
    String? chosen,
  }) async => arrivalOf(
    await _calls.answerAddedBook(
      id: id,
      body: AddedBookAnswer(
        question: question,
        candidate: candidate,
        chosen: chosen,
      ),
    ),
  );

  @override
  Future<Arrival> undo(String id) async =>
      arrivalOf(await _calls.undoAddedBook(id: id));

  @override
  Future<RecordsFound> search(String id, RecordSearch wanted) async {
    final found = await _calls.searchAddedBook(
      id: id,
      body: AddedBookSearch(
        title: wanted.title,
        author: wanted.author,
        isbn: wanted.isbn,
      ),
    );
    return RecordsFound(found.question, [
      for (final one in found.candidates) _choice(one),
    ], silent: found.silent);
  }

  @override
  Future<Arrival> lookAgain(String id) async =>
      arrivalOf(await _calls.lookUpAddedBook(id: id));

  @override
  Future<Arrival> backToFile(String id) async =>
      arrivalOf(await _calls.leaveAddedBookAsItIs(id: id));

  @override
  Future<void> letAiLook({required bool on}) async {
    await _models.save(await _models.read(), {'lookForBooks': on});
  }

  @override
  Future<BookFacts> facts(String id) async =>
      factsOf(await _calls.addedBookDetails(id: id));

  @override
  Future<BookFacts> write(String id, String field, Object? value) async =>
      factsOf(
        await _calls.editAddedBookDetail(
          id: id,
          field: field,
          body: AddedBookDetailInput(value: value),
        ),
      );

  @override
  Future<BookFacts> restore(String id, String field) async =>
      factsOf(await _calls.restoreAddedBookDetail(id: id, field: field));
}

Arrival arrivalOf(AddedBook item) => Arrival(
  key: item.key,
  file: item.name_,
  bytes: item.bytes,
  id: item.id,
  sent: item.received,
  stage: switch (item.state) {
    AddedBookState.uploading => ArrivalStage.sending,
    AddedBookState.checking => ArrivalStage.checking,
    AddedBookState.added => ArrivalStage.added,
    AddedBookState.alreadyThere => ArrivalStage.alreadyThere,
    AddedBookState.failed => ArrivalStage.failed,
  },
  problem: switch (item.reason) {
    null => null,
    AddedBookReason.unsupported => ArrivalProblem.unsupported,
    AddedBookReason.protected => ArrivalProblem.protected,
    AddedBookReason.damaged => ArrivalProblem.damaged,
    AddedBookReason.empty => ArrivalProblem.empty,
    AddedBookReason.chapterTooLong => ArrivalProblem.chapterTooLong,
    AddedBookReason.changed => ArrivalProblem.changed,
    AddedBookReason.noSpace => ArrivalProblem.noSpace,
    AddedBookReason.server => ArrivalProblem.server,
  },
  retry: item.retry ?? false,
  everyone: item.audience == AddedBookAudience.everyone,
  mayShare: item.mayShare,
  addedAt: item.addedAt,
  book: switch (item.book) {
    null => null,
    final book => NewBook(
      id: book.id,
      title: book.title,
      authors: book.authors,
      format: book.format,
      cover: book.cover,
    ),
  },
  fit: switch (item.fitted) {
    null => null,
    final fitted => ArrivalFit([
      for (final change in fitted.changes) ?_change(change),
    ], undo: fitted.undo),
  },
  question: switch (item.question) {
    null => null,
    final asked => BookQuestion(
      asked.id,
      switch (asked.about) {
        AddedBookAbout.book => QuestionAbout.book,
        AddedBookAbout.series => QuestionAbout.series,
        AddedBookAbout.author => QuestionAbout.author,
        AddedBookAbout.record => QuestionAbout.record,
      },
      [for (final one in asked.candidates) _choice(one)],
      subject: asked.subject,
    ),
  },
  lookup: switch (item.lookup) {
    null => null,
    final lookup => BookLookup(
      switch (lookup.identity) {
        AddedBookIdentity.looking => BookIdentity.looking,
        AddedBookIdentity.certain => BookIdentity.certain,
        AddedBookIdentity.asking => BookIdentity.asking,
        AddedBookIdentity.unknown => BookIdentity.unknown,
      },
      filling: lookup.filling,
      silent: lookup.silent ?? const [],
      unreached: lookup.nobodyAnswered ?? false,
    ),
  },
  closed: switch (item.notLookedUp) {
    null => null,
    AddedBookNotLookedUp.keptFromAi => LookupClosed.keptFromAi,
    AddedBookNotLookedUp.unavailable => LookupClosed.unsaid,
  },
  offersAi: item.offerAi ?? false,
);

BookChoice _choice(AddedBookCandidate one) => BookChoice(
  one.id,
  one.name_,
  authors: one.authors,
  books: one.books,
  number: one.number,
  cover: one.cover,
  source: one.source,
  published: one.published,
);

FitChange? _change(AddedBookChange change) => switch (change) {
  AddedBookChange(kind: AddedBookChangeKind.author, :final to?) => FitChange(
    FitKind.author,
    to,
  ),
  AddedBookChange(
    kind: AddedBookChangeKind.series,
    :final series?,
    :final number,
  ) =>
    FitChange(FitKind.series, series.name_, id: series.id, number: number),
  AddedBookChange(kind: AddedBookChangeKind.edition, of: final book?) =>
    FitChange(FitKind.edition, book.title, id: book.id),
  _ => null,
};

BookFacts factsOf(AddedBookDetails found) => BookFacts(
  [
    for (final detail in found.fields)
      _fact(
        detail.field,
        detail.value,
        detail.source,
        library: found.library?.name_,
        editable: detail.editable,
      ),
  ],
  identifiers: [
    for (final one in found.identifiers)
      _fact(one.kind, one.value, one.source, library: found.library?.name_),
  ],
  library: found.library?.name_,
);

BookFact _fact(
  String field,
  Object? value,
  AddedBookDetailSource source, {
  String? library,
  bool editable = false,
}) => BookFact(
  field,
  value,
  origin: switch (source.kind) {
    AddedBookDetailSourceKind.file => FactOrigin.file,
    AddedBookDetailSourceKind.person => FactOrigin.person,
    AddedBookDetailSourceKind.library => FactOrigin.library,
    AddedBookDetailSourceKind.source => FactOrigin.source,
    AddedBookDetailSourceKind.connection => FactOrigin.connection,
  },
  source: source.kind == AddedBookDetailSourceKind.connection
      ? library
      : source.name_ ?? source.id,
  link: _page(source.link),
  yours: source.you ?? false,
  editable: editable,
);

Uri? _page(String? link) => switch (Uri.tryParse(link ?? '')) {
  final page? when page.isScheme('https') || page.isScheme('http') => page,
  _ => null,
};
