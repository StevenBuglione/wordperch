import '../../domain/book_facts.dart';
import 'queue.dart';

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
