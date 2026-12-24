import 'dart:typed_data';

import '../../domain/arrival.dart';
import '../../domain/book_facts.dart';

class AddingShelf {
  const AddingShelf(
    this.items, {
    this.limits = const AddingLimits(),
    this.mayAdd = false,
  });
  final List<Arrival> items;
  final AddingLimits limits;
  final bool mayAdd;
}

abstract interface class AddingDoor {
  Future<AddingShelf> list();
  Future<Arrival> announce(String key, String name, int bytes);
  Future<Arrival> send(String id, int from, Uint8List bytes);
  Future<Arrival> read(String id);
  Future<Arrival> show(String id, {required bool everyone});
  Future<void> remove(String id);
  Future<Arrival> answer(
    String id,
    String question, {
    String? candidate,
    String? chosen,
  });
  Future<Arrival> undo(String id);
  Future<BookFacts> facts(String id);
  Future<BookFacts> write(String id, String field, Object? value);
  Future<BookFacts> restore(String id, String field);
}
