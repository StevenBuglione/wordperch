import '../api.dart';
import 'notes.dart';

/// Preserve the server's pagination cursor. Pending writes are projected only
/// after the server page has been read, and never replace a newer revision.
extension NoteOverlay on NoteQueue {
  List<Json> overBook(String bookId, List<Json> remote) {
    final notes = {
      for (final n in remote)
        if (!removed.contains(n['id'])) n['id'] as String: n,
    };
    for (final item in taken.values.where((v) => v['bookId'] == bookId)) {
      final id = item['id'] as String;
      if (_newer(item, notes[id])) notes[id] = item;
    }
    for (final item in waiting.where((v) => v['bookId'] == bookId)) {
      final id = item['id'] as String;
      switch (item['kind']) {
        case 'add':
          notes[id] = {
            'body': '',
            ...item['input'] as Json,
            'id': id,
            'bookId': bookId,
          };
        case 'change':
          final prev = notes[id];
          if (prev != null) notes[id] = {...prev, 'body': item['body']};
        case 'delete':
          notes.remove(id);
      }
    }
    return notes.values.toList();
  }

  List<Json> overNotebook(Iterable<Json> remote) {
    final entries = {
      for (final n in remote)
        if (!removed.contains(n['id'])) n['id'] as String: n,
    };
    final titles = {
      for (final n in entries.values)
        if (n['bookId'] != null) n['bookId']: n['bookTitle'],
    };
    void apply(String id, Json item, {required bool insert}) {
      final existing = entries[id];
      final body = item['body'] as String? ?? '';
      final kind = body.trim().isEmpty ? 'highlight' : 'note';
      if (existing != null) {
        entries[id] = {
          ...existing,
          'body': body,
          'revision': ?item['revision'],
          if (const {'note', 'highlight'}.contains(existing['kind']))
            'kind': kind,
        };
      } else if (insert) {
        final chapter = item['chapter'] == null
            ? null
            : 'Chapter ${item['chapter']}';
        entries[id] = {
          'id': id,
          'bookId': item['bookId'],
          'title': chapter ?? 'Highlight',
          'bookTitle': titles[item['bookId']] ?? '',
          'chapter': chapter ?? item['href'],
          'body': body,
          'kind': kind,
          'quote': item['quote'],
          'createdAt':
              item['createdAt'] ?? DateTime.now().millisecondsSinceEpoch,
          'revision': ?item['revision'],
          'href': '${item['href']}#${item['start']}',
        };
      }
    }

    for (final entry in taken.entries) {
      if (_newer(entry.value, entries[entry.key])) {
        apply(entry.key, entry.value, insert: false);
      }
    }
    for (final v in waiting) {
      final id = v['id'] as String;
      switch (v['kind']) {
        case 'add':
          apply(id, {
            ...v['input'] as Json,
            'bookId': v['bookId'],
          }, insert: true);
        case 'change':
          apply(id, v, insert: false);
        case 'delete':
          entries.remove(id);
      }
    }
    return entries.values.toList();
  }

  bool _newer(Json item, Json? old) =>
      (item['revision'] as int? ?? 1) > (old?['revision'] as int? ?? 0);
}
