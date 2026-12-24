import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/book_outline.dart';

void main() {
  final rows = outlineOf(
    const [
      {'title': ' One ', 'depth': 0, 'href': 'a', 'offset': 0},
      {'title': 'Two', 'depth': 9, 'href': 'b', 'offset': 40},
      {'title': '', 'href': 'b', 'offset': 60},
      {'title': 'Elsewhere', 'href': 'gone'},
      {'title': 'Three', 'href': 'c'},
    ],
    const ['cover', 'a', 'b', 'c'],
  );

  test('entries without a name or a place in the book are left out', () {
    expect([for (final row in rows) row.title], ['One', 'Two', 'Three']);
    expect(rows[1], (title: 'Two', depth: 3, section: 2, offset: 40));
  });

  test('a place belongs to the last entry at or before it', () {
    expect(outlineAt(rows, 0, 0), -1);
    expect(outlineAt(rows, 1, 500), 0);
    expect(outlineAt(rows, 2, 39), 0);
    expect(outlineAt(rows, 2, 40), 1);
    expect(outlineAt(rows, 3, 0), 2);
  });
}
