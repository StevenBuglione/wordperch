import 'dart:convert';
import 'offline/storage.dart';

/// The same reader/display-specific preference and JSON string array used
/// by Kotlin NotebookData.NotePins. Serialize read-modify-write across tabs.
class NotePins {
  NotePins(this.store, String owner) : key = 'notebook.pins.$owner';
  final QueueStore? store;
  final String key;
  Set<String> ids = const {};
  Future<void> load() => _access(null);
  Future<void> toggle(String id) => _access(id);
  Future<void> _access(String? change) async {
    final storage = store;
    Set<String> apply(Set<String> current) {
      final next = Set.of(current);
      if (change != null && !next.remove(change)) next.add(change);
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
