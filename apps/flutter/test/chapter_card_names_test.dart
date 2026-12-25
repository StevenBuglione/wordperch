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
}
