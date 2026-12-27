import '../../data/api.dart';

class SampleProjects {
  final rows = <Json>[];
  final closed = <String>{}, private = <String>{};
  final laterChats = <String, int>{};
  int _made = 0;

  static const water = 'water', compared = 'lamp';
  static const waterChats = ['lamp', 'moon', 'crossing'];

  void seed() {
    if (rows.isNotEmpty) return;
    rows.add({
      'id': water,
      'name': 'Books about water',
      'goal': 'Compare how each one uses the sea',
      'books': ['v1', 'test', 'v3'],
      'updatedAt': DateTime.now().millisecondsSinceEpoch - 3600000,
    });
  }

  Json? of(String? id) => rows.where((row) => row['id'] == id).firstOrNull;

  List<String> booksOf(Json row) => (row['books'] as List).cast<String>();

  Json make(Json body) {
    final row = {
      'id': 'project-${++_made}',
      'name': body['name'],
      'goal': body['goal'] ?? '',
      'books': [...?body['books'] as List?],
      'updatedAt': DateTime.now().millisecondsSinceEpoch,
    };
    rows.insert(0, row);
    return row;
  }

  void change(Json row, Json body) {
    for (final key in const ['name', 'goal', 'books']) {
      if (body[key] case final Object value) row[key] = value;
    }
  }

  void hold(Json row, String? book) {
    final books = booksOf(row);
    if (book != null && !books.contains(book)) row['books'] = [...books, book];
  }

  Json wire(Json row, String Function(String book) title, int chats) => {
    ...row,
    'chatCount': chats,
    'books': [
      for (final book in booksOf(row))
        {
          'id': book,
          'title': title(book),
          'standing': closed.contains(book)
              ? 'closed'
              : private.contains(book)
              ? 'private'
              : 'open',
        },
    ],
  };

  Json space(Json project, List<Json> chats) {
    final id = project['id'] as String;
    final later = laterChats[id] ?? 0;
    return {
      'project': project,
      'ai': true,
      'chats': chats,
      'chatCount': chats.length,
      'laterChats': later,
      'known': [
        if (id == water && !_forgotten.contains('*'))
          for (final (key, words, thread, title) in _known)
            if (!_forgotten.contains(key))
              {
                'id': key,
                'text': words,
                'kind': 'view',
                'byReader': false,
                'createdAt': 1,
                'updatedAt': 1,
                'sources': [
                  {'thread': thread, 'message': 'answer', 'title': title},
                ],
              },
      ],
      'archivedChats': 0,
      'laterKnown': 0,
    };
  }

  final _forgotten = <String>{};
  bool forget(String id) =>
      _known.any((line) => line.$1 == id) && _forgotten.add(id);
  void forgetAll() => _forgotten.add('*');

  static const _known = [
    (
      'sea',
      'All three open with someone waiting for the water to change.',
      'lamp',
      'Is the keeper telling the truth',
    ),
    (
      'tide',
      'You want the real science of tides beside the two stories.',
      'moon',
      'Why there are two tides a day',
    ),
  ];
}
