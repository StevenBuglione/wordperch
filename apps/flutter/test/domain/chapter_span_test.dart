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

  test('the length stays the same from either file', () {
    final printed = sharedBook.printed!;
    ChapterSpan from(int section, int spoken) => ChapterSpan.words(
      printed,
      printed.all[1],
      section,
      spoken,
      word: (offset) => offset * spoken ~/ 1000,
    );
    final before = from(0, 900), after = from(1, 2400);
    expect(before.total, 1000);
    expect(after.total, 1000);
    expect(before.done(0, 540), 0);
    expect(before.done(0, 900), 400);
    expect(after.done(1, 0), 400);
    expect(after.done(1, 720), 1000);
    expect(after.place(700), (section: 1, unit: 360));
    expect(before.place(200), (section: 0, unit: 720));
  });
}
