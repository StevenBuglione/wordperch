import 'dart:convert';

import 'package:http/http.dart' as http;

class FrontServer {
  FrontServer(
    this.books, {
    this.covers = true,
    this.reachable = true,
    this.authors = const ['Mae Linden'],
  });
  final List<String> authors;
  final List<Map<String, Object?>> books;
  final bool covers;
  bool reachable;
  final asked = <String>[];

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
    if (covers) 'covers': books.take(3).toList(),
  };

  http.Response? call(http.BaseRequest request) {
    if (request.method != 'GET') return null;
    final path = request.url.path.split('/api/v2/').last;
    final query = request.url.queryParameters;
    asked.add('$path ${query['sort'] ?? ''}'.trim());
    if (!reachable && path != 'me') throw http.ClientException('No server');
    int of(String status) => books.where((b) => b['status'] == status).length;
    return switch (path) {
      'books' => _json({
        'books': [
          for (final book in books)
            if (query['status'] == null || book['status'] == query['status'])
              book,
        ],
        'libraries': ['Books'],
        'total': query['status'] == null ? books.length : of(query['status']!),
        'counts': {
          'all': books.length,
          for (final status in ['reading', 'unread', 'finished'])
            status: of(status),
        },
      }),
      'series' => _json({
        'series': [_group('The Quiet Coast', 0), _group('The Harbour', 1)],
      }),
      'authors' => _json({
        'authors': [
          for (final (i, name) in authors.indexed) _group(name, i == 0 ? 1 : 0),
        ],
      }),
      'me/shelves' => _json({'mine': <Object>[], 'shared': <Object>[]}),
      'me/lists' => _json({'lists': <Object>[]}),
      _ when path.endsWith('/cover') => http.Response('', 404),
      _ => null,
    };
  }
}
