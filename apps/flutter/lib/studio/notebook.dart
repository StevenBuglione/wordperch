import '../data/api.dart';
import 'sample_books.dart';

class SampleNotebook {
  SampleNotebook(this.empty);
  final bool empty;
  static const at = 1742400000;
  static Json _note(String id, int index, String body) {
    final b = fixtureBooks[index], quote = b.line;
    const start = 'The crossing\n\n';
    return {
      'id': id,
      'bookId': index == 0 ? 'test' : 'v$index',
      'bookTitle': b.title,
      'kind': 'note',
      'chapter': 1,
      'href': 'a',
      'start': start.length,
      'end': start.length + quote.length,
      'quote': quote,
      'body': body,
      'createdAt': at - index * 3600,
      'revision': 1,
    };
  }

  late final _notes = <String, Json>{
    if (!empty) ...{
      'n': {
        ..._note(
          'n',
          0,
          'The missing bridge\n\nA map can be precise and still be out of date. What does Mara trust more than the map?\n\n#memory #maps',
        ),
        'revision': 2,
      },
      'lamp': _note(
        'lamp',
        1,
        'What disappears in the first chapter?\n\nThe light from the lighthouse.\n\n#flashcard',
      ),
      'garden': _note(
        'garden',
        2,
        'An orchard in winter\n\nA single fruit marks the end of the season.\n\n#memory',
      ),
      'water': _note(
        'water',
        3,
        'The pull of the Moon\n\nLook for a connection to the tide lines on Mara’s map.\n\n#maps',
      ),
      'passage': {..._note('passage', 4, ''), 'kind': 'highlight'},
    },
  };
  late final _drafts = <String, Json>{
    if (!empty) 'desk': _note('desk', 0, 'A question for the next chapter\n\n'),
  };
  final _previous = <String, List<Json>>{
    'n': [_note('n', 0, 'The old map is incomplete.')],
  };

  List<Json> sources(String id) => [
    for (final note in _notes.values)
      if (note['bookId'] == id &&
          note['kind'] == 'note' &&
          note['href'] != null)
        note,
  ];
  List<Json> forBook(String id) => [
    for (final note in sources(id))
      {...note, 'chapter': 'Chapter ${note['chapter']}'},
  ];

  Json highlights(Map<String, String> filters, {required bool display}) {
    final from = int.tryParse(filters['from'] ?? '') ?? 0;
    final search = (filters['q'] ?? '').toLowerCase();
    final entries = [
      for (final note in _notes.values.take(3))
        {
          ...note,
          'updatedAt': note['createdAt'],
          'note': display ? '' : (note['body'] as String).split('\n').first,
          'tags': <String>['passage'],
        }..remove('body'),
    ];
    final matches = entries
        .where(
          (row) =>
              (filters['book'] == null || filters['book'] == row['bookId']) &&
              (filters['tag'] == null || filters['tag'] == 'passage') &&
              (row['createdAt'] as int) >= from &&
              [
                row['bookTitle'],
                row['quote'],
                row['note'],
              ].join(' ').toLowerCase().contains(search),
        )
        .toList();
    return {
      'total': matches.length,
      'highlights': matches,
      'tags': [if (entries.isNotEmpty) 'passage'],
      'books': [
        for (final row in entries)
          {'id': row['bookId'], 'title': row['bookTitle'], 'count': 1},
      ],
    };
  }

  Object? reply(String method, String path, Json input, List<Json> books) {
    if (path == 'notebook' || path == 'notes/search') {
      return {
        'notes': [
          for (final item in _notes.values)
            {
              ...item,
              'title': (item['body'] as String).split('\n').first,
              'chapter': 'Chapter ${item['chapter']}',
              'href': "${item['href']}#${item['start']}",
            },
        ],
        'more': false,
      };
    }
    if (path == 'note-drafts') return {'drafts': _drafts.values.toList()};
    if (path.startsWith('note-drafts/')) {
      _drafts.remove(path.split('/').last);
      return {};
    }
    final pieces = path.split('/');
    if (pieces.length == 3 &&
        pieces.first == 'books' &&
        {'notes', 'note-drafts'}.contains(pieces.last)) {
      final book = pieces[1];
      if (method == 'GET') {
        return {
          'notes': _notes.values.where((n) => n['bookId'] == book).toList(),
        };
      }
      final id = input['id'] as String? ?? 'note-${_notes.length}';
      final item = <String, dynamic>{
        ...input,
        'kind': 'note',
        'id': id,
        'bookId': book,
        'bookTitle': books.where((b) => b['id'] == book).firstOrNull?['title'],
        'revision': 1,
        'createdAt': at + _notes.length,
      };
      if (pieces.last == 'note-drafts') return _drafts[id] = item;
      _drafts.remove(id);
      return _notes[id] = item;
    }
    if (path.startsWith('notes/')) {
      final id = pieces[1], current = _notes[id];
      if (current == null) return null;
      final versions = _previous[id] ??= [];
      if (method == 'DELETE') {
        _notes.remove(id);
        return {};
      }
      if (pieces.last == 'revisions') {
        return {
          'revisions': [current, ...versions.reversed],
        };
      }
      if (method == 'PATCH' || pieces.last == 'restore') {
        final body = pieces.last == 'restore'
            ? versions.firstWhere(
                (v) => v['revision'] == input['revision'],
              )['body']
            : input['body'];
        versions.add(current);
        return _notes[id] = {
          ...current,
          'body': body,
          'revision': (current['revision'] as int) + 1,
        };
      }
    }
    return null;
  }
}
