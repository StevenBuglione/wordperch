import 'dart:typed_data';

import 'package:wordperch_playground/data/adding/door.dart';
import 'package:wordperch_playground/data/adding/files.dart';
import 'package:wordperch_playground/domain/arrival.dart';
import 'package:wordperch_playground/domain/book_facts.dart';
import 'package:wordperch_playground/domain/record_search.dart';
import 'package:wordperch_playground/domain/wire_values.dart' show ApiFailure;

class PaperFile implements AddingFile {
  PaperFile(this.name, [this.bytes = 2400000]);
  @override
  final String name;
  @override
  final int bytes;
  bool lost = false, forgotten = false;

  @override
  Future<Uint8List> part(int from, int to) async {
    if (lost) throw const FileLost();
    return Uint8List(to - from);
  }

  @override
  Future<void> forget() async => forgotten = true;
}

class PaperFiles implements AddingFiles {
  List<AddingFile> next = const [];
  final saved = <String, AddingFile>{};

  @override
  Future<List<AddingFile>> choose({bool several = true}) async => next;

  @override
  Future<AddingFile> keep(String key, AddingFile file) async =>
      saved[key] = file;

  @override
  Future<Map<String, AddingFile>> kept() async => {
    for (final MapEntry(:key, :value) in saved.entries)
      if (value is! PaperFile || !value.forgotten) key: value,
  };
}

class Landing {
  const Landing({
    this.id,
    this.title,
    this.authors = const ['Mae Linden'],
    this.problem,
    this.retry = false,
    this.there = false,
    this.fit,
    this.question,
    this.answered,
    this.lookup,
    this.closed,
    this.offersAi = false,
  });
  final String? id, title;
  final List<String> authors;
  final ArrivalProblem? problem;
  final bool retry, there, offersAi;
  final ArrivalFit? fit, answered;
  final BookQuestion? question;
  final BookLookup? lookup;
  final LookupClosed? closed;
}

class AddingStandIn implements AddingDoor {
  AddingStandIn({
    this.landings = const {},
    this.mayAdd = true,
    this.mayLookUp = false,
    this.everyone = true,
    this.mayShare = true,
    this.limits = const AddingLimits(),
  });
  final Map<String, Landing> landings;
  final AddingLimits limits;
  final items = <String, Arrival>{};
  final said = <String>[];
  final details = <String, BookFacts>{};
  RecordsFound records = const RecordsFound('s1', []);
  bool mayLookUp;
  bool mayAdd, everyone, mayShare, reachable = true, checked = true;
  bool joined = false;
  bool? agreed;
  int moved = 0, _made = 0;
  int atOnce = 0, _sending = 0;
  Future<void> Function()? wait;

  Future<void> _heard(String what) async {
    said.add(what);
    if (!reachable) throw const ApiFailure(0, 'network');
    await wait?.call();
  }

  Arrival _find(String id) => items.values.firstWhere(
    (item) => item.id == id,
    orElse: () => throw const ApiFailure(404, 'not_found'),
  );

  Arrival _set(
    Arrival item, {
    ArrivalStage? stage,
    int? sent,
    bool? everyone,
    NewBook? book,
    ArrivalFit? fit,
    BookQuestion? question,
    BookLookup? lookup,
    LookupClosed? closed,
    ArrivalProblem? problem,
    bool retry = false,
    bool offersAi = false,
  }) => items[item.key] = Arrival(
    key: item.key,
    file: item.file,
    bytes: item.bytes,
    id: item.id,
    addedAt: item.addedAt,
    mayShare: mayShare,
    everyone: everyone ?? item.everyone,
    sent: sent ?? item.sent,
    stage: stage ?? item.stage,
    problem: problem,
    retry: retry,
    book: book ?? item.book,
    fit: fit,
    question: question,
    lookup: lookup,
    closed: closed ?? item.closed,
    offersAi: offersAi && agreed == null,
  );

  void close(String id, LookupClosed why) {
    final item = _find(id);
    _set(item, lookup: item.lookup, closed: why);
  }

  void learn(String id, BookLookup? lookup, {ArrivalFit? fit}) =>
      _set(_find(id), lookup: lookup, fit: fit);

  Arrival _check(Arrival item) {
    if (item.stage != ArrivalStage.checking) return item;
    final land = landings[item.file] ?? const Landing();
    if (land.problem case final problem?) {
      return _set(
        item,
        stage: ArrivalStage.failed,
        problem: problem,
        retry: land.retry,
      );
    }
    return _set(
      item,
      stage: land.there ? ArrivalStage.alreadyThere : ArrivalStage.added,
      book: NewBook(
        id: land.id ?? 'book-${item.id}',
        cover: land.id != null,
        title: land.title ?? item.name,
        authors: land.authors,
        format: item.file.split('.').last,
      ),
      fit: land.fit,
      question: land.question,
      lookup: land.lookup,
      closed: land.closed,
      offersAi: land.offersAi,
    );
  }

  @override
  Future<AddingShelf> list() async {
    await _heard('list');
    if (checked) items.values.toList().forEach(_check);
    return AddingShelf(
      [...items.values.toList().reversed],
      limits: limits,
      mayAdd: mayAdd,
      mayLookUp: mayLookUp,
    );
  }

  @override
  Future<Arrival> announce(String key, String name, int bytes) async {
    await _heard('announce $name');
    if (!mayAdd) throw const ApiFailure(403, 'permission_denied');
    return items[key] ??= Arrival(
      key: key,
      file: name,
      bytes: bytes,
      id: 'a${++_made}',
      addedAt: _made,
      everyone: everyone,
      mayShare: mayShare,
      stage: ArrivalStage.sending,
    );
  }

  @override
  Future<Arrival> send(String id, int from, Uint8List bytes) async {
    _sending++;
    if (_sending > atOnce) atOnce = _sending;
    try {
      await _heard('send $id $from ${bytes.length}');
      final item = _find(id);
      if (moved > 0) {
        moved--;
        throw const ApiFailure(409, 'upload_moved');
      }
      if (from != item.sent) throw const ApiFailure(409, 'upload_moved');
      final sent = from + bytes.length;
      return _set(
        item,
        sent: sent,
        stage: sent == item.bytes ? ArrivalStage.checking : item.stage,
      );
    } finally {
      _sending--;
    }
  }

  @override
  Future<Arrival> read(String id) async {
    await _heard('read $id');
    return checked ? _check(_find(id)) : _find(id);
  }

  @override
  Future<Arrival> show(String id, {required bool everyone}) async {
    await _heard('show $id $everyone');
    if (!mayShare) throw const ApiFailure(403, 'sharing_denied');
    if (joined && !everyone) throw const ApiFailure(409, 'book_joined');
    final item = _find(id);
    return _set(
      item,
      everyone: everyone,
      fit: item.fit,
      question: item.question,
      lookup: item.lookup,
    );
  }

  @override
  Future<void> remove(String id) async {
    await _heard('remove $id');
    items.remove(_find(id).key);
  }

  @override
  Future<Arrival> answer(
    String id,
    String question, {
    String? candidate,
    String? chosen,
  }) async {
    await _heard('answer $id ${candidate ?? chosen}');
    final item = _find(id);
    final searched = question == records.question;
    if (item.question?.id != question && !searched) {
      throw const ApiFailure(409, 'question_changed');
    }
    final land = landings[item.file];
    final record = searched || item.question?.about == QuestionAbout.record;
    return _set(
      item,
      lookup: !record
          ? item.lookup
          : BookLookup(
              candidate == null ? BookIdentity.unknown : BookIdentity.certain,
            ),
      fit: candidate == null && chosen == null ? null : land?.answered,
    );
  }

  @override
  Future<Arrival> undo(String id) async {
    await _heard('undo $id');
    final item = _find(id);
    if (item.fit?.undo != true) {
      throw const ApiFailure(409, 'nothing_to_undo');
    }
    return _set(item);
  }

  @override
  Future<RecordsFound> search(String id, RecordSearch wanted) async {
    await _heard(
      'search $id ${wanted.isbn ?? '${wanted.title} / ${wanted.author}'}',
    );
    return records;
  }

  @override
  Future<Arrival> lookAgain(String id) async {
    await _heard('look $id');
    return _set(_find(id), lookup: const BookLookup(BookIdentity.looking));
  }

  @override
  Future<Arrival> backToFile(String id) async {
    await _heard('back $id');
    details.remove(id);
    return _set(_find(id));
  }

  @override
  Future<void> letAiLook({required bool on}) async {
    await _heard('ai $on');
    agreed = on;
    for (final item in items.values.toList()) {
      if (!item.offersAi) continue;
      _set(item, fit: item.fit, question: item.question, lookup: item.lookup);
    }
  }

  BookFacts _facts(String id) => details[id] ??= BookFacts(
    [
      BookFact('title', _find(id).book!.title, editable: true),
      BookFact('authors', _find(id).book!.authors, editable: true),
      const BookFact('language', 'en', editable: true),
      const BookFact('date', '2008-04-01', editable: true),
    ],
    identifiers: const [BookFact('isbn', '9780000000002')],
  );

  @override
  Future<BookFacts> facts(String id) async {
    await _heard('facts $id');
    return _facts(id);
  }

  BookFacts _written(String id, String field, BookFact fact) {
    final before = _facts(id);
    final known = before.of(field) != null;
    return details[id] = BookFacts([
      for (final old in before.fields) old.field == field ? fact : old,
      if (!known) fact,
    ], identifiers: before.identifiers);
  }

  @override
  Future<BookFacts> write(String id, String field, Object? value) async {
    await _heard('write $id $field $value');
    if (field == 'title' && value == null ||
        field == 'number' && value is! num?) {
      throw const ApiFailure(422, 'invalid_metadata');
    }
    return _written(
      id,
      field,
      BookFact(
        field,
        value,
        origin: FactOrigin.person,
        yours: true,
        editable: true,
      ),
    );
  }

  @override
  Future<BookFacts> restore(String id, String field) async {
    await _heard('restore $id $field');
    return _written(id, field, BookFact(field, 'From file', editable: true));
  }
}
