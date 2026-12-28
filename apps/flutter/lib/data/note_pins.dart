import 'dart:convert';

import 'offline/storage.dart';

class NotePins {
  NotePins(this.store, String owner) : key = keyFor(owner);
  static String keyFor(String owner) => 'notebook.pins.$owner';
  final QueueStore? store;
  final String key;
  Set<String> ids = const {};
  late bool known = store == null;

  Future<void> load() async {
    try {
      await _access(null);
    } finally {
      known = true;
    }
  }

  Future<void> put(String id, {required bool pinned}) =>
      _access((id: id, pinned: pinned));

  Future<void> _access(({String id, bool pinned})? change) async {
    final storage = store;
    Set<String> apply(Set<String> current) {
      final next = Set.of(current);
      if (change case (:final id, :final pinned)) {
        pinned ? next.add(id) : next.remove(id);
      }
      return Set.unmodifiable(next);
    }

    if (storage == null) {
      ids = apply(ids);
      return;
    }
    var next = ids;
    await storage.access([key], (b) {
      final source = b[key];
      final decoded = source == null ? <dynamic>[] : jsonDecode(source);
      if (decoded is! List || decoded.any((id) => id is! String)) {
        throw const StorageFailure();
      }
      next = apply(decoded.cast<String>().toSet());
      if (change != null) b[key] = jsonEncode(next.toList());
    });
    ids = next;
  }
}
