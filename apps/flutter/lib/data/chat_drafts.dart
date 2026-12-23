import 'dart:convert';

import '../domain/chat_attachment.dart';
import 'api.dart';
import 'offline/storage.dart';

class ChatDrafts {
  ChatDrafts(this.store, this.owner);
  final QueueStore? store;
  final String owner;
  static const _key = 'chat.drafts';
  Map<String, ChatDraft> _drafts = const {};

  static Map<String, ChatDraft> decode(String? raw) {
    if (raw == null) return const {};
    try {
      final saved = jsonDecode(raw);
      if (saved is! Json) return const {};
      return {
        for (final entry in saved.entries)
          entry.key: ?ChatDraft.fromJson(entry.value),
      };
    } on FormatException {
      return const {};
    }
  }

  static String? encode(Map<String, ChatDraft> drafts) => drafts.isEmpty
      ? null
      : jsonEncode({
          for (final entry in drafts.entries) entry.key: entry.value.toJson(),
        });

  Future<ChatDraft?> read(String thread) async {
    await _access((_) {});
    return _drafts[thread];
  }

  Future<void> keep(String thread, ChatDraft draft) => _access((bucket) {
    _drafts = keepDraft(_drafts, thread, draft);
    bucket?[_key] = encode(_drafts);
  });

  Future<void> _access(void Function(Map<String, String?>? bucket) use) async {
    final storage = store;
    if (storage == null) return use(null);
    try {
      await storage.access(['notes.lastReader', _key], (bucket) {
        final mine = bucket['notes.lastReader'] == owner;
        _drafts = mine ? decode(bucket[_key]) : const {};
        use(mine ? bucket : null);
      });
    } on Object catch (_) {
      use(null);
    }
  }
}
