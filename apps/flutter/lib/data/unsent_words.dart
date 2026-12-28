import 'package:flutter/foundation.dart' show listEquals;

import '../domain/wire_values.dart' show Json;
import 'offline/latest_rows.dart';
import 'offline/storage.dart';

class UnsentWords {
  UnsentWords(QueueStore store, String owner)
    : _kept = LatestRows(store, keyFor(owner), _valid);

  static String keyFor(String owner) => 'notes.words.$owner';

  final LatestRows _kept;

  static bool _valid(Json row) =>
      row['id'] is String && _list(row['from']) && _list(row['now']);
  static bool _list(Object? value) =>
      value is List && value.every((it) => it is String);

  Future<List<String>?> find(String id, {required List<String> from}) async {
    await _kept.refresh();
    final row = _kept.all.where((it) => it['id'] == id).firstOrNull;
    if (row == null) return null;
    if (listEquals((row['from'] as List).cast<String>(), from)) {
      return (row['now'] as List).cast<String>();
    }
    await drop(id);
    return null;
  }

  Future<void> keep(
    String id, {
    required List<String> from,
    required List<String> now,
  }) => _kept.put(
    id,
    listEquals(from, now) ? null : {'id': id, 'from': from, 'now': now},
  );

  Future<void> drop(String id) => _kept.put(id, null);

  Future<void> clear(String under, {String? except}) async {
    await _kept.refresh();
    final gone = [
      for (final row in _kept.all)
        if (row['id'] case final String id
            when id.startsWith(under) &&
                (except == null || !id.startsWith(except)))
          id,
    ];
    await Future.wait([for (final id in gone) drop(id)]);
  }
}
