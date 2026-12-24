import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/studio/catch_up/novel.dart';
import 'package:wordperch_playground/studio/catch_up/science.dart';

import '../support/book_quotes.dart';

const _checked = 'test/fixtures/catch_up_quotes.json';
final _books = Platform.environment['BOOK_TEXTS'];

void main() {
  final kept = jsonDecode(File(_checked).readAsStringSync()) as Map;
  final samples = [
    (
      novelReturn,
      'pride/pride.txt',
      RegExp(
        r'^.*\bchapter [ivxl]+\.?\]?\s*$',
        multiLine: true,
        caseSensitive: false,
      ),
    ),
    (
      scienceReturn,
      'origin/origin.txt',
      RegExp(r'^CHAPTER [IVXL]+\.\s*$', multiLine: true),
    ),
  ];
  for (final (book, file, heading) in samples) {
    test('every quote from ${book.title} was found in its chapter', () {
      final seen = (kept[book.source] as Map).cast<String, List<Object?>>();
      for (final line in quotesOf(book)) {
        expect(
          seen['${line.chapter}'],
          contains(fingerprint(line.words)),
          reason: 'Chapter ${line.chapter}: ${line.words}',
        );
      }
    });

    test(
      'the quotes from ${book.title} match the whole book',
      () {
        final chapters = chaptersOf(
          File('$_books/$file').readAsStringSync(),
          heading,
        );
        expect(chapters, hasLength(book.headings.length));
        for (final line in quotesOf(book)) {
          expect(chapters[line.chapter], contains(plainWords(line.words)));
        }
      },
      skip: _books == null ? 'Set BOOK_TEXTS to compare with the books' : null,
    );
  }

  test('nobody keeps a passage as long as a page', () {
    for (final (book, _, _) in samples) {
      for (final line in quotesOf(book).skip(1)) {
        expect(line.words.length, lessThan(320));
      }
    }
  });
}
