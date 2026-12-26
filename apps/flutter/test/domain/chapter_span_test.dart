import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/chapter_span.dart';

import '../support/printed_books.dart';

void main() {
  test('a book of files spans the whole file', () {
    final span = ChapterSpan.letters(null, null, 1, 1000);
    expect(span.total, 1000);
    expect(span.share(1, 250), .25);
    expect(span.place(250), (section: 1, unit: 250));
    expect(span.place(1000), (section: 1, unit: 1000));
  });

  test('a chapter across files is one stretch from either file', () {
    final printed = sharedBook.printed!, second = printed.all[1];
    for (final section in [0, 1]) {
      final span = ChapterSpan.letters(printed, second, section, 1000);
      expect(span.total, 700);
      expect(span.share(0, 600), 0);
      expect(span.share(1, 0), closeTo(4 / 7, .001));
      expect(span.share(1, 300), 1);
      expect(span.place(100), (section: 0, unit: 700));
      expect(span.place(500), (section: 1, unit: 100));
    }
  });

  test('words of another file are counted by its share', () {
    final printed = sharedBook.printed!;
    final span = ChapterSpan.words(
      printed,
      printed.all[1],
      0,
      1000,
      word: (offset) => offset,
    );
    expect(span.parts, [
      (section: 0, first: 600, count: 400),
      (section: 1, first: 0, count: 600),
    ]);
  });
}
