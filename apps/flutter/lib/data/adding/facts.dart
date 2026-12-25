import '../../domain/book_facts.dart';
import '../api.dart';
import '../api/calls.g.dart';
import '../api/models.g.dart';
import 'queue.dart';
import 'server.dart' show factsOf;

abstract interface class FactDesk {
  Future<BookFacts> facts();
  Future<BookFacts> write(Map<String, Object?> values);
  Future<BookFacts> restore(Iterable<String> fields);
}

class ArrivalFacts implements FactDesk {
  const ArrivalFacts(this.queue, this.key);
  final AddingQueue queue;
  final String key;

  @override
  Future<BookFacts> facts() => queue.facts(key);
  @override
  Future<BookFacts> write(Map<String, Object?> values) =>
      queue.write(key, values);
  @override
  Future<BookFacts> restore(Iterable<String> fields) =>
      queue.restore(key, fields);
}

class ShelvedFacts implements FactDesk {
  ShelvedFacts(Api api, this.book, this.changed) : _calls = ApiCalls(api);
  final ApiCalls _calls;
  final String book;
  final void Function() changed;

  @override
  Future<BookFacts> facts() async =>
      factsOf(await _calls.bookDetails(id: book));

  @override
  Future<BookFacts> write(Map<String, Object?> values) => _each([
    for (final MapEntry(key: field, :value) in values.entries)
      () => _calls.editBookDetail(
        id: book,
        field: field,
        body: AddedBookDetailInput(value: value),
      ),
  ]);

  @override
  Future<BookFacts> restore(Iterable<String> fields) => _each([
    for (final field in fields)
      () => _calls.restoreBookDetail(id: book, field: field),
  ]);

  Future<BookFacts> _each(List<Future<AddedBookDetails> Function()> all) async {
    AddedBookDetails? after;
    try {
      for (final change in all) {
        after = await change();
      }
    } finally {
      if (after != null) changed();
    }
    return after == null ? facts() : factsOf(after);
  }
}
