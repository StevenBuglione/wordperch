import 'dart:convert';

import 'api.dart';
import 'discovery.dart';

class HighlightFilter {
  const HighlightFilter({this.words = '', this.book, this.tag, this.from});
  final String words;
  final String? book, tag;
  final int? from;
  Json get body => {
    'q': words.trim(),
    'book': ?book,
    'tag': ?tag,
    'from': ?from,
  };
  Map<String, String> get query => {
    if (words.trim().isNotEmpty) 'q': words.trim(),
    'book': ?book,
    'tag': ?tag,
    'from': ?from?.toString(),
  };
}

class HighlightPage {
  HighlightPage(Json value)
    : rows = items(value, 'highlights'),
      books = items(value, 'books'),
      tags = (value['tags'] as List? ?? []).cast<String>(),
      total = value['total'] as int? ?? 0,
      cursor = value['next'] as String?;
  final List<Json> rows, books;
  final List<String> tags;
  final int total;
  final String? cursor;
}

class Highlights {
  const Highlights(this.api);
  final Api api;
  Future<HighlightPage> page(HighlightFilter filter, [String? cursor]) async =>
      HighlightPage(
        await api.get(
          Operation.readerHighlights,
          query: {...filter.query, 'cursor': ?cursor},
        ),
      );
  Future<String> text(HighlightFilter filter, String format) async =>
      utf8.decode(
        (await api.call(
          Operation.readerHighlightExport,
          query: {...filter.query, 'format': format},
        )).bytes,
      );
}
