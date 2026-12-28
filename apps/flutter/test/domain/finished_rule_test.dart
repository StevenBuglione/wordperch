import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api/models.g.dart' as wire;
import 'package:wordperch_playground/data/catalog.dart';

Map<String, Object?> _row({required int percent, int? finishedAt}) => {
  'id': 'lantern',
  'title': 'The Lantern',
  'library': 'Stories',
  'progressPercent': percent,
  'coverPath': 'books/lantern/cover',
  'finishedAt': ?finishedAt,
};

void main() {
  for (final (what, percent, finishedAt, status) in const [
    ('unread', 0, null, 'unread'),
    ('being read', 40, null, 'reading'),
    ('on its last page', 99, null, 'reading'),
    ('finished one word early', 99, 1700000000, 'finished'),
    ('marked finished halfway', 40, 1700000000, 'finished'),
    ('read to the end', 100, null, 'finished'),
  ]) {
    test('a book $what is $status on Home and on its own page', () {
      final row = _row(percent: percent, finishedAt: finishedAt);
      for (final book in [
        CatalogBook.home(wire.HomeBook.fromJson(row)),
        CatalogBook.fromJson(row),
      ]) {
        expect(book.status, status);
        expect(book.finished, status == 'finished');
        expect(book.begun, status == 'reading');
      }
    });
  }

  test('what the server says about a book comes first', () {
    final book = CatalogBook.fromJson({
      ..._row(percent: 99),
      'status': 'finished',
    });
    expect(book.finished, isTrue);
    expect(book.begun, isFalse);
  });

  test('only the catalog decides from a percentage that a book is read', () {
    final alone = RegExp(r'\bbook\.percent (<|>=|==|>) (99|100)\b');
    final found = [
      for (final file in Directory(
        'lib',
      ).listSync(recursive: true).whereType<File>())
        if (file.path.endsWith('.dart') &&
            file.path != 'lib/data/catalog.dart' &&
            alone.hasMatch(file.readAsStringSync()))
          file.path,
    ];
    expect(found, isEmpty, reason: 'Ask book.finished or book.begun instead');
  });
}
