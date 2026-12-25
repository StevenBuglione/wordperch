import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/book_outline.dart';
import 'package:wordperch_playground/domain/book_parts.dart';

OutlineEntry _entry(String title, int depth, int section) =>
    (title: title, depth: depth, section: section, offset: 0);

void main() {
  test('a book with parts keeps every chapter in one of them', () {
    final parts = bookParts(
      [
        _entry('Book One', 0, 1),
        _entry('1', 1, 2),
        _entry('2', 1, 3),
        _entry('Book Two', 0, 4),
        _entry('3', 1, 5),
        _entry('4', 1, 6),
        _entry('Afterword', 0, 7),
      ],
      [2, 3, 5, 6, 7],
    );
    expect(parts, [
      (title: 'Book One', first: 0, last: 1),
      (title: 'Book Two', first: 2, last: 4),
    ]);
  });

  test('chapters with their own headings are not parts', () {
    expect(
      bookParts(
        [
          _entry('Chapter 1', 0, 0),
          _entry('A scene', 1, 0),
          _entry('Chapter 2', 0, 1),
          _entry('Another scene', 1, 1),
        ],
        [0, 1],
      ),
      isEmpty,
    );
  });

  test('a flat book, one part and no outline have no parts', () {
    expect(
      bookParts([_entry('1', 0, 0), _entry('2', 0, 1)], [0, 1]),
      isEmpty,
    );
    expect(
      bookParts(
        [_entry('Only part', 0, 0), _entry('1', 1, 1), _entry('2', 1, 2)],
        [1, 2],
      ),
      isEmpty,
    );
    expect(bookParts(const [], [0, 1]), isEmpty);
  });
}
