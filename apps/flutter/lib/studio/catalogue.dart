import 'package:collection/collection.dart';

import '../data/api.dart';
import 'sample_books.dart';

class SampleCatalogue {
  SampleCatalogue(List<Json> books) {
    final writers = groupBy(books, (b) => b['author'] as String);
    for (final entry in writers.entries) {
      final titles = entry.value;
      final id = authorId(entry.key);
      authors[id] = {
        'id': id,
        'name': entry.key,
        'books': _ordered(titles),
        'read': _finished(titles),
        'cover': titles.first['id'],
        'series': titles.map((t) => t['seriesId']).nonNulls.toSet().length,
      };
    }
    final volumes = books.where((book) => book['seriesId'] != null);
    for (final item in groupBy(volumes, (b) => b['seriesId'] as int).entries) {
      final titles = _ordered(item.value);
      final author = titles.first['author'] as String;
      final next =
          titles.firstWhereOrNull((b) => b['status'] == 'unread') ??
          item.value.firstWhereOrNull((b) => b['status'] == 'reading');
      series[item.key.toString()] = {
        'id': item.key,
        'name': titles.first['series'],
        'cover': item.value.first['id'],
        'author': author,
        'authorId': authorId(author),
        'books': titles,
        'missing': <int>[],
        'next': ?next?['id'],
        'read': _finished(titles),
      };
    }
  }

  final authors = <String, Json>{};
  final series = <String, Json>{};
  static final _authors = sampleBooks.map((b) => b.author).toSet().toList();
  static final _series = sampleBooks
      .map((b) => b.series)
      .nonNulls
      .toSet()
      .toList();
  static String authorId(String name) =>
      (3 + _authors.indexOf(name)).toString().padLeft(3, '0');
  static int seriesId(String name) => 12 + _series.indexOf(name);
  static int _finished(List<Json> titles) =>
      titles.where((b) => b['status'] == 'finished').length;
  static String _standing(List<Json> titles) =>
      titles.any((b) => b['status'] == 'reading')
      ? 'reading'
      : _finished(titles) == titles.length
      ? 'finished'
      : 'unread';
  static List<Json> _ordered(List<Json> titles) => [
    for (final entry in groupBy(titles, (book) => book['seriesId']).entries)
      ...entry.key == null
          ? entry.value
          : entry.value.sortedBy((book) => book['number'] as int),
  ];

  List<Json> summaries(
    Map<String, Json> source,
    bool Function(String) matches,
  ) => [
    for (final group in source.values)
      if (matches(group['name'] as String))
        {
          ...group,
          'books': (group['books'] as List<Json>).length,
          'covers': (group['books'] as List<Json>).take(3).toList(),
          'status': _standing(group['books'] as List<Json>),
        },
  ];
}
