import 'dart:convert';

import 'package:http/http.dart' as http;

class FrontServer {
  FrontServer(
    this.books, {
    this.covers = true,
    this.reachable = true,
    this.authors = const ['Mae Linden'],
    this.people = const {},
    this.own = false,
    this.series = const ['The Quiet Coast', 'The Harbour'],
    this.saga = const {},
    this.found = const {},
    this.home,
    this.minutes,
    this.facts = const {},
  });
  Map<String, Object?>? home;
  final List<int>? minutes;
  final Map<String, Map<String, Object?>> facts;
  final Map<String, Object?> found;
  final Map<String, Object?> saga;
  final bool own;
  final List<String> series;
  final Map<String, Map<String, Object?>> people;
  final List<String> authors;
  List<Map<String, Object?>> books;
  Map<String, Object?> late = const {};
  String? refusal;
  final bool covers;
  bool reachable;
  final asked = <String>[], searched = <String>[];

  static List<Map<String, Object?>> shelf(int count) => [
    book(1, status: 'reading', percent: 37),
    book(2, status: 'finished', percent: 100),
    for (var i = 3; i <= count; i++) book(i, words: 105000),
  ];

  static Map<String, Object?> book(
    int id, {
    String? title,
    String author = 'Mae Linden',
    String status = 'unread',
    int percent = 0,
    int? words,
  }) => {
    'id': '$id',
    'title': title ?? 'Tide $id',
    'author': author,
    'library': 'Books',
    'status': status,
    'progressPercent': percent,
    'coverState': 'none',
    'words': ?words,
  };

  http.Response _json(Object value) => http.Response.bytes(
    utf8.encode(jsonEncode(value)),
    200,
    headers: {'content-type': 'application/json'},
  );

  Map<String, Object?> _group(String name, int read) => {
    'id': name,
    'name': name,
    'books': 3,
    'read': read,
    'author': 'Mae Linden',
    'cover': '1',
    if (own)
      'covers': [
        for (var i = 0; i < 2; i++) {...books.last, 'id': '$name $i'},
      ]
    else if (covers)
      'covers': books.take(3).toList(),
  };

  http.Response _author(String name) {
    final written = [
      for (final book in books)
        if (book['author'] == name) book,
    ];
    return _json({
      'id': name,
      'name': name,
      'books': written,
      'read': written.where((b) => b['status'] == 'finished').length,
      'series': 0,
      ...?people[name],
    });
  }

  http.Response? call(http.BaseRequest request) {
    if (request.method != 'GET') return null;
    final path = request.url.path.split('/api/v2/').last;
    final query = request.url.queryParameters;
    asked.add('$path ${query['sort'] ?? ''}'.trim());
    if (query['query'] case final words? when path == 'books') {
      searched.add('${query['status'] ?? 'all'} $words');
    }
    if (!reachable && path != 'me') throw http.ClientException('No server');
    if (refusal case final code? when path == 'books') {
      return http.Response(jsonEncode({'code': code}), 503);
    }
    final words = (query['query'] ?? '').toLowerCase();
    final books = [
      for (final book in this.books)
        if (path != 'books' ||
            '${book['title']} ${book['author']}'.toLowerCase().contains(words))
          book,
    ];
    int of(String status) => books.where((b) => b['status'] == status).length;
    return switch (path) {
      'books' => _json({
        'books': [
          for (final book in books)
            if (query['status'] == null || book['status'] == query['status'])
              book,
        ],
        ...late,
        'libraries': ['Books'],
        'total': query['status'] == null ? books.length : of(query['status']!),
        'counts': {
          'all': books.length,
          for (final status in ['reading', 'unread', 'finished'])
            status: of(status),
        },
      }),
      'series' => _json({
        'series': [
          for (final (i, name) in series.indexed) _group(name, i == 1 ? 1 : 0),
        ],
      }),
      'authors' => _json({
        'authors': [
          for (final (i, name) in authors.indexed) _group(name, i == 0 ? 1 : 0),
        ],
      }),
      'home' when home != null => _json({
        'readerName': 'Lee',
        'canRead': true,
        'notes': <Object>[],
        'books': <Object>[],
        ...home!,
      }),
      'me/stats' when minutes != null => _json({
        'today': 20446,
        'zone': '+00:00',
        'days': [
          for (final (i, value) in minutes!.indexed)
            {'day': 20446 - minutes!.length + 1 + i, 'minutes': value},
        ],
      }),
      'me/shelves' => _json({'mine': <Object>[], 'shared': <Object>[]}),
      'me/lists' => _json({'lists': <Object>[]}),
      'search' => _json({'query': query['query'] ?? '', ...found}),
      _
          when path.endsWith('/detail') &&
              facts.containsKey(path.split('/')[1]) =>
        _json({
          'book': FrontServer.book(int.parse(path.split('/')[1])),
          'canRead': true,
          'sections': <Object>[],
          'notes': <Object>[],
          ...?facts[path.split('/')[1]],
        }),
      _ when path.startsWith('books/') && path.split('/').length == 2 => _json({
        'book': {
          ...books.firstWhere((b) => b['id'] == path.substring(6)),
          'coverPath': '/x',
        },
      }),
      _ when path.startsWith('series/') => _json({
        'id': Uri.decodeComponent(path.substring(7)),
        'name': Uri.decodeComponent(path.substring(7)),
        'author': 'Mae Linden',
        'authorId': 'Mae Linden',
        'books': books,
        'read': of('finished'),
        ...saga,
      }),
      _ when path.startsWith('authors/') && !path.endsWith('/portrait') =>
        _author(Uri.decodeComponent(path.substring(8))),
      _ when path.endsWith('/cover') || path.endsWith('/portrait') =>
        http.Response('', 404),
      _ => null,
    };
  }
}
