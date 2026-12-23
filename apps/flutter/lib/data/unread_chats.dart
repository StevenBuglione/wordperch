import 'dart:convert';

import 'offline/storage.dart';

class UnreadChats {
  UnreadChats(this.store, this.owner);
  final QueueStore? store;
  final String owner;
  static const _key = 'chat.unread';
  static const most = 200;

  static Set<String> decode(String? raw) {
    if (raw == null) return {};
    try {
      final saved = jsonDecode(raw);
      return saved is List ? saved.whereType<String>().toSet() : {};
    } on FormatException {
      return {};
    }
  }

  Future<Set<String>> read() async {
    var found = <String>{};
    await _access((bucket) => found = decode(bucket[_key]));
    return found;
  }

  Future<void> keep(Set<String> ids) => _access(
    (bucket) =>
        bucket[_key] = ids.isEmpty ? null : jsonEncode(ids.take(most).toList()),
  );

  Future<void> _access(void Function(Map<String, String?> bucket) use) async {
    try {
      await store?.access(['notes.lastReader', _key], (bucket) {
        if (bucket['notes.lastReader'] == owner) use(bucket);
      });
    } on Object catch (_) {}
  }
}
