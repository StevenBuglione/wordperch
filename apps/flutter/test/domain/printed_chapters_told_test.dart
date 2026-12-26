import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/printed_chapters.dart';

typedef _Row = Map<String, dynamic>;

List<_Row> _rows(_Row from, String name) =>
    (from[name] as List).cast<Map<String, dynamic>>();

void main() {
  final cases =
      (jsonDecode(
                File(
                  '../../tests/fixtures/printed-chapters.json',
                ).readAsStringSync(),
              )
              as List)
          .cast<_Row>();

  for (final one in cases) {
    test('The server and the app say the same: ${one['name']}', () {
      final files = _rows(one, 'files'), rows = _rows(one, 'chapters');
      final several = one['printed'] == true;
      final printed = PrintedChapters.of(
        contents: _rows(one, 'contents'),
        sections: files,
        files: [for (final file in files) file['href'] as String],
        told: [
          if (several)
            for (final row in rows)
              if (row['starts'] == true) row,
        ],
      );
      expect(printed != null, several);
      if (printed == null) return;
      for (final row in rows) {
        final href = row['href'] as String;
        final offset = row['offset'] as int, ends = row['ends'] as int;
        for (final at in [offset, ends - 1]) {
          final here = printed.holding(href, at)!;
          expect(here.number, row['number'], reason: '$href $at');
          expect(here.title, row['title'] ?? '', reason: '$href $at');
          expect(
            printed.all.contains(here),
            row['listed'],
            reason: '$href $at',
          );
        }
        final file = printed.fileOf(href);
        final words = printed
            .between(
              (section: file, offset: offset),
              (section: file, offset: ends),
            )
            .words;
        expect(words, closeTo(row['words'] as int, 1));
      }
    });
  }

  test('An empty answer means every file is a chapter', () {
    const contents = [
      {'title': 'Chapter 1', 'href': 'a', 'offset': 0, 'depth': 0},
      {'title': 'Chapter 2', 'href': 'a', 'offset': 50, 'depth': 0},
    ];
    const sections = [
      {'href': 'a', 'length': 100, 'words': 20, 'minutes': 1},
    ];
    PrintedChapters? of(List<_Row>? told) => PrintedChapters.of(
      contents: contents,
      sections: sections,
      files: ['a'],
      told: told,
    );
    expect(of([]), isNull);
    expect(of(null)?.all.length, 2);
  });
}
