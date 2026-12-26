import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/catch_up.dart';
import 'package:wordperch_playground/domain/last_lines.dart';
import 'package:wordperch_playground/domain/previously.dart';

BookLine line(int start, {int chapter = 1}) => BookLine(
  'line $start',
  chapter,
  href: 'c$chapter',
  start: start,
  end: start + 9,
);

RecapLine told(int at, {bool last = false}) => RecapLine(
  words: 'words $at',
  href: 'a',
  start: at,
  end: at + 5,
  last: last,
);

void main() {
  test('a written recap is told in order: before, now, still open', () {
    final story = CatchUp(
      path: [for (var i = 0; i < 5; i++) CatchUpItem('path $i', line(i * 10))],
      now: CatchUpItem('now', line(80)),
      open: [CatchUpItem('open', line(70)), CatchUpItem('more', line(60))],
    );
    expect(
      [for (final item in Previously.key(story)) item.words],
      ['path 3', 'path 4', 'now', 'open'],
    );
  });

  test('without one the marks are told in the order of the book', () {
    final story = CatchUp(marked: [line(50, chapter: 2), line(9), line(90)]);
    expect(
      [
        for (final item in Previously.key(story))
          (item.from.href, item.from.start),
      ],
      [('c1', 9), ('c1', 90), ('c2', 50)],
    );
  });

  test('never more than five lines, and the last ones always end it', () {
    final last = [for (var i = 0; i < 4; i++) told(100 + i, last: true)];
    expect(Previously.arrange([], [], last), last);
    final all = Previously.arrange([], [
      for (var i = 0; i < 6; i++) told(i),
    ], last);
    expect(all, hasLength(5));
    expect(all.last.start, 103);
    expect(all.where((one) => one.last), hasLength(1));
  });

  test('a late answer never repeats a line or interrupts the ending', () {
    final last = [told(100, last: true), told(101, last: true)];
    final shown = [told(1), told(2)];
    final later = Previously.arrange(shown, [told(2), told(3)], last);
    expect([for (final one in later) one.start], [1, 2, 3, 100, 101]);
    final ending = [told(1), told(100, last: true)];
    expect(Previously.arrange(ending, [told(5)], last), ending);
  });

  test('a passage is told as a whole sentence', () {
    const text = 'One.\n\nMrs. Orme had the map. Nobody else knew it.\n\nEnd.';
    final from = text.indexOf('had');
    final whole = wholeSentence(text, from, from + 7)!;
    expect(text.substring(whole.start, whole.end), 'Mrs. Orme had the map.');
    expect(wholeSentence(text, from, from + 7, most: 5), isNull);
    expect(wholeSentence(text, 5, 500), isNull);
  });
}
