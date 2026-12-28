import 'dart:convert';

import 'offline/storage.dart';

class UnreadChats {
  UnreadChats(this.store, this.owner);
  final QueueStore? store;
  final String owner;
  static const unnamed = ['chat.unread'];
  static String keyFor(String owner) => 'chat.unread.$owner';
  late final _key = keyFor(owner);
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

  Future<void> _access(Mutation use) async {
    try {
      await store?.access([_key, ...unnamed], (bucket) {
        forget(bucket, unnamed);
        use(bucket);
      });
    } on Object catch (_) {}
  }
}
