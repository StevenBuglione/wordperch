import '../../domain/wire_values.dart' show Json;
import 'storage.dart';

class LatestRows {
  LatestRows(QueueStore store, String key, bool Function(Json) valid)
    : _kept = StoredQueue(store, key, valid);

  final StoredQueue _kept;
  final _waiting = <String, Json?>{};
  Future<void>? _writing;
  bool _more = false;

  Iterable<Json> get all => [
    for (final row in _kept.items)
      if (!_waiting.containsKey(row['id'])) row,
    ..._waiting.values.nonNulls,
  ];

  Future<void> refresh() async {
    try {
      await _kept.refresh();
    } on StorageFailure catch (_) {}
  }

  Future<void> put(String id, Json? row) {
    _waiting
      ..remove(id)
      ..[id] = row;
    _more = true;
    return _writing ??= _drain().whenComplete(() => _writing = null);
  }

  Future<void> _drain() async {
    while (_more) {
      _more = false;
      final batch = {..._waiting};
      try {
        await _kept.update((rows) {
          rows
            ..removeWhere((row) => batch.containsKey(row['id']))
            ..addAll(batch.values.nonNulls);
        });
      } on StorageFailure catch (_) {
        continue;
      }
      _waiting.removeWhere(
        (id, row) => batch.containsKey(id) && identical(batch[id], row),
      );
    }
  }
}
