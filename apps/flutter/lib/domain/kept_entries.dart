import 'dart:convert';

import 'wire_values.dart' show Json;

const _starts = [
  'notes.waiting',
  'notes.drafts',
  'notes.words',
  'cards.waiting',
  'places.left',
  'reader.waiting.',
  'chat.drafts',
  'chat.place',
  'notebook.unsent',
  'notebook.page.',
  'notebook.steps.',
  'saved.',
];
const _maps = ['chat.drafts', 'reader.waiting.'];
const _remembered = 200;

bool isKeptEntry(String key) => _starts.any(key.startsWith);

class KeptEntry {
  const KeptEntry(
    this.value,
    this.at, {
    this.rows = const {},
    this.gone = const {},
  });

  factory KeptEntry.decode(String raw) {
    final json = jsonDecode(raw) as Json;
    Map<String, int> stamps(String name) =>
        (json[name] as Json? ?? const {}).cast<String, int>();
    return KeptEntry(
      json['value'] as String?,
      json['at'] as int,
      rows: stamps('rows'),
      gone: stamps('gone'),
    );
  }

  final String? value;
  final int at;
  final Map<String, int> rows, gone;

  String encode() => jsonEncode({
    'value': value,
    'at': at,
    if (rows.isNotEmpty) 'rows': rows,
    if (gone.isNotEmpty) 'gone': gone,
  });

  static KeptEntry written(
    String key,
    KeptEntry? before,
    String? value,
    int now,
  ) {
    final old = _Rows.of(key, before?.value)?.rows ?? const {};
    final next = _Rows.of(key, value)?.rows ?? const {};
    final gone = {
      for (final MapEntry(key: id, value: stamp)
          in (before?.gone ?? const <String, int>{}).entries)
        if (!next.containsKey(id)) id: stamp,
      for (final id in old.keys)
        if (!next.containsKey(id)) id: now,
    };
    final latest = gone.entries.toList()
      ..sort((a, b) => b.value.compareTo(a.value));
    return KeptEntry(
      value,
      now,
      rows: {
        for (final MapEntry(key: id, value: row) in next.entries)
          id: jsonEncode(old[id]) == jsonEncode(row)
              ? before?.rows[id] ?? now
              : now,
      },
      gone: Map.fromEntries(latest.take(_remembered)),
    );
  }

  static KeptEntry carried(
    String key,
    KeptEntry? held,
    String? copy, {
    required int reached,
    required int now,
  }) {
    if (held == null) return written(key, null, copy, now);
    if (copy == held.value) return held;
    final next = reached >= held.at ? copy : _joined(key, held, copy, reached);
    return next == held.value ? held : written(key, held, next, now);
  }

  static String? _joined(
    String key,
    KeptEntry held,
    String? copy,
    int reached,
  ) {
    final ours = _Rows.of(key, held.value), theirs = _Rows.of(key, copy);
    if (ours == null && held.value != null ||
        theirs == null && copy != null ||
        ours != null && theirs != null && ours.map != theirs.map) {
      return held.value;
    }
    final mine = ours?.rows ?? const <String, Object?>{};
    final other = theirs?.rows ?? const <String, Object?>{};
    bool unseen(Map<String, int> stamps, String id) =>
        (stamps[id] ?? 0) > reached;
    final joined = {
      for (final MapEntry(key: id, value: row) in mine.entries)
        if (unseen(held.rows, id))
          id: row
        else if (other.containsKey(id))
          id: other[id],
      for (final MapEntry(key: id, value: row) in other.entries)
        if (!mine.containsKey(id) && !unseen(held.gone, id)) id: row,
    };
    if (joined.isEmpty) return null;
    return jsonEncode((ours ?? theirs)!.map ? joined : joined.values.toList());
  }
}

class _Rows {
  const _Rows(this.rows, {required this.map});
  final Map<String, Object?> rows;
  final bool map;

  static _Rows? of(String key, String? raw) {
    if (raw == null) return null;
    final Object? value;
    try {
      value = jsonDecode(raw);
    } on FormatException {
      return null;
    }
    if (value is Json && _maps.any(key.startsWith)) {
      return _Rows(value, map: true);
    }
    if (value is! List<Object?>) return null;
    final rows = <String, Object?>{};
    for (final row in value) {
      final name = _name(row);
      var id = name;
      for (var again = 2; rows.containsKey(id); again++) {
        id = '$name#$again';
      }
      rows[id] = row;
    }
    return _Rows(rows, map: false);
  }

  static String _name(Object? row) {
    if (row is! Json) return jsonEncode(row);
    if (row['operationId'] case final String operation) return operation;
    final parts = [
      for (final field in const ['owner', 'kind', 'id', 'bookId', 'recording'])
        if (row[field] case final String part) part,
      if (row['over'] is bool) '${row['at']}',
    ];
    return parts.isEmpty ? jsonEncode(row) : parts.join(' ');
  }
}
