import 'dart:convert';

/// Device-only fields from Kotlin Personalization. Preserve fields owned by
/// other screens when changing the navigation, including unknown keys.
class Personalization {
  const Personalization._(this._fields);
  static const defaults = Personalization._({});
  static const key = 'appearance.v1';
  static const starts = ['home', 'library', 'notebook'];
  static const destinations = [
    'home',
    'library',
    'series',
    'authors',
    'chats',
    'notebook',
  ];
  final Map<String, dynamic> _fields;
  static Personalization read(String? raw) {
    if (raw != null) {
      try {
        final parsed = jsonDecode(raw);
        if (parsed is Map<String, dynamic>) return Personalization._(parsed);
      } on FormatException {
        return defaults;
      }
    }
    return defaults;
  }

  String get stored => jsonEncode(_fields);
  bool enabled(String name, {bool fallback = true}) =>
      _fields[name] is bool ? _fields[name] as bool : fallback;
  Object? get noteOrder => _fields['noteOrder'];
  String get start =>
      starts.contains(_fields['start']) ? _fields['start'] as String : 'home';
  Personalization change(String name, Object value) =>
      Personalization._({..._fields, name: value});

  List<String> get order {
    final value = _fields['order'];
    final ordered = value is List
        ? value
              .whereType<String>()
              .where(destinations.contains)
              .toSet()
              .toList()
        : <String>[];
    if (!ordered.contains('chats') && ordered.contains('notebook')) {
      ordered.insert(ordered.indexOf('notebook'), 'chats');
    }
    return {...ordered, ...destinations}.toList();
  }

  List<String> tabs({required bool phone, required bool chats}) => [
    for (final item in order)
      if (switch (item) {
        'series' ||
        'authors' => !phone && enabled('libraryTabs', fallback: false),
        'chats' => chats,
        _ => true,
      })
        item,
  ];
  Personalization move(
    int index,
    int by, {
    required bool phone,
    required bool chats,
  }) {
    final visible = tabs(phone: phone, chats: chats);
    final target = index + by;
    if (by == 0 ||
        index < 0 ||
        index >= visible.length ||
        target < 0 ||
        target >= visible.length) {
      return this;
    }
    visible.insert(target, visible.removeAt(index));
    final reordered = visible.iterator;
    return change('order', [
      for (final id in order)
        if (visible.contains(id) && reordered.moveNext())
          reordered.current
        else
          id,
    ]);
  }
}
