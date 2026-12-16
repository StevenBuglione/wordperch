import 'dart:convert';
import '../domain/answer_part.dart';
import 'api.dart';
import 'offline/storage.dart';

class AnswerPins {
  AnswerPins(this.store, Uri server, String reader, String book)
    : key = 'ask.pins.${ownerKey(server, reader, display: false)}.$book';
  final QueueStore store;
  final String key;
  List<AnswerPart> parts = const [];
  bool pinned(AnswerPart part) =>
      parts.any((p) => p.id == part.id && part.caption == p.caption);

  Future<void> load() => _access(null);
  Future<void> toggle(AnswerPart part) => _access(part);

  Future<void> _access(AnswerPart? edit) async {
    late List<AnswerPart> entries;
    // Reload under the same cross-tab lock as offline edits. Never replace
    // an unreadable pin list with an empty workspace.
    await store.access([key], (values) {
      final raw = values[key];
      entries = raw == null
          ? []
          : (jsonDecode(raw) as List).cast<Json>().map(AnswerPart.new).toList();
      if (edit == null) return;
      final add = !pinned(edit);
      entries.removeWhere((p) => p.id == edit.id);
      if (add) entries.add(edit);
      values[key] = jsonEncode([for (final p in entries) p.raw]);
    });
    parts = entries;
  }
}
