import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/book_outline.dart';

void main() {
  test('a chapter name loses only its own number', () {
    expect(withoutItsNumber('Chapter 5: The Door', 5), 'The Door');
    expect(withoutItsNumber('CHAPTER V. The Door', 5), 'The Door');
    expect(withoutItsNumber('5 — The Door', 5), 'The Door');
    expect(withoutItsNumber('Chapter 5: The Door', 6), 'Chapter 5: The Door');
    expect(withoutItsNumber('1984: A Year', 3), '1984: A Year');
    expect(withoutItsNumber('The Door', 5), 'The Door');
  });

  test('a chapter number is read from the name, first or last', () {
    expect(itsNumber('CHAPTER XIV'), 14);
    expect(itsNumber('Capítulo 3: El mar'), 3);
    expect(itsNumber('A note for Miss Bennet. CHAPTER VII.'), 7);
    expect(itsNumber('The Second Map'), isNull);
    expect(
      withoutItsNumber('A note for Miss Bennet. CHAPTER VII.', 7),
      'A note for Miss Bennet.',
    );
  });

  test('a chapter begins and ends inside a file that holds several', () {
    OutlineEntry row(int section, int offset) =>
        (title: '', depth: 0, section: section, offset: offset);
    final rows = [row(0, 0), row(1, 200), row(1, 700), row(2, 0), row(4, 50)];
    ChapterSpan at(int section, int offset) =>
        chapterSpan(rows, section, offset, 1000);
    expect(at(0, 10), (start: 0, end: 1000, begins: true, ends: false));
    expect(at(1, 100), (start: 0, end: 200, begins: false, ends: true));
    expect(at(1, 200), (start: 200, end: 700, begins: true, ends: true));
    expect(at(1, 900), (start: 700, end: 1000, begins: true, ends: true));
    expect(at(2, 5), (start: 0, end: 1000, begins: true, ends: false));
    expect(at(3, 5), (start: 0, end: 1000, begins: false, ends: false));
    expect(at(4, 60), (start: 50, end: 1000, begins: true, ends: true));
    expect(chapterSpan(const [], 0, 5, 1000), (
      start: 0,
      end: 1000,
      begins: true,
      ends: true,
    ));
  });
}
