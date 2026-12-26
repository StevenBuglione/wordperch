import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/recording.dart';

RecordedChapter mark(int part, int start, {int? end}) =>
    (title: null, part: part, start: start, end: end);

void main() {
  final book = Recording(
    [60000, 40000, null],
    [mark(0, 5000), mark(0, 30000), mark(1, 0, end: 25000), mark(2, 0)],
  );

  test('A place belongs to the chapter that began before it', () {
    expect(book.chapterAt((part: 0, at: 29999)), 0);
    expect(book.chapterAt((part: 0, at: 30000)), 1);
    expect(book.chapterAt((part: 0, at: 0)), 0);
    expect(book.chapterAt((part: 1, at: 39000)), 2);
    expect(Recording([1000], []).chapterAt(Recording.beginning), isNull);
  });

  test('A chapter ends at its mark, the next chapter or the file’s end', () {
    expect([for (var i = 0; i < 4; i++) book.endOf(i)], [
      30000,
      60000,
      25000,
      null,
    ]);
  });

  test('A point on the timeline stays inside its chapter', () {
    expect(book.within(1, .5), (part: 0, at: 45000));
    expect(book.within(1, 1), (part: 0, at: 59500));
    expect(book.within(3, .5), isNull);
  });

  test('Moving crosses files in both directions and stops at the ends', () {
    expect(book.moved((part: 0, at: 50000), 30000), (part: 1, at: 20000));
    expect(book.moved((part: 1, at: 5000), -15000), (part: 0, at: 50000));
    expect(book.moved((part: 0, at: 5000), -15000), (part: 0, at: 0));
    expect(book.moved((part: 1, at: 39000), 30000), (part: 2, at: 29000));
    expect(book.moved((part: 2, at: 90000), 30000), (part: 2, at: 120000));
    final short = Recording([10000], [mark(0, 0)]);
    expect(short.moved((part: 0, at: 5000), 30000), (part: 0, at: 10000));
  });

  test('Moving back into a file of unknown length stops at its edge', () {
    final odd = Recording([null, 10000], [mark(0, 0), mark(1, 0)]);
    expect(odd.moved((part: 1, at: 5000), -15000), (part: 1, at: 0));
  });

  test('What is left is known only when every remaining length is', () {
    expect(book.leftFrom((part: 0, at: 10000)), isNull);
    final whole = Recording(book.lengths, book.chapters)..learn(2, 20000);
    expect(whole.leftFrom((part: 0, at: 10000)), 110000);
    expect(whole.learn(2, 5), isFalse);
    expect(book.lengths.last, isNull);
  });

  test('Only a place clearly past this one counts as further on', () {
    const here = (part: 1, at: 10000);
    expect(Recording.beyond((part: 1, at: 40000), here), isFalse);
    expect(Recording.beyond((part: 1, at: 40001), here), isTrue);
    expect(Recording.beyond((part: 2, at: 0), here), isTrue);
    expect(Recording.beyond((part: 0, at: 99999), here), isFalse);
  });

  test('A saved place that no longer fits is brought inside', () {
    expect(book.fitted((part: 0, at: 99999)), (part: 0, at: 60000));
    expect(book.fitted((part: 7, at: 5)), Recording.beginning);
  });
}
