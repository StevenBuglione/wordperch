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
    int? said(String title) =>
        numberSaidBy((title: title, depth: 0, section: 0, offset: 0));
    expect(said('CHAPTER XIV'), 14);
    expect(said('Capítulo 3: El mar'), 3);
    expect(said('A note for Miss Bennet. CHAPTER VII.'), 7);
    expect(said('The Second Map'), isNull);
    expect(
      withoutItsNumber('A note for Miss Bennet. CHAPTER VII.', 7),
      'A note for Miss Bennet.',
    );
  });
}
