import 'dart:convert';
import 'package:uuid/uuid.dart';
import 'api.dart';
import 'notes.dart';

/// Scoped to a single LibrarySession. A lost reply must reuse the same
/// annotation id, including when the same answer is reopened.
class AnswerSaves {
  AnswerSaves(this.notes);
  final Annotations notes;
  final _ids = <String, String>{};
  final _working = <String>{};
  final _saved = <String>{};
  String _key(String book, Json entry) => jsonEncode([
    book,
    entry['href'],
    entry['start'],
    entry['end'],
    entry['quote'],
    entry['body'],
  ]);
  bool saved(String book, Json entry) => _saved.contains(_key(book, entry));
  Future<bool> save(String book, Json entry) async {
    if (notes.api.isDisplay) throw const ApiFailure(403, 'read_only');
    final key = _key(book, entry);
    if (_saved.contains(key) || !_working.add(key)) return false;
    try {
      final id = _ids.putIfAbsent(key, () => const Uuid().v4());
      await notes.add(book, {...entry, 'id': id});
      _saved.add(key);
      return true;
    } finally {
      _working.remove(key);
    }
  }
}
