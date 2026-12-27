import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/first_met.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';

void main() {
  const words = ReaderStrings('en');

  test('the first chapter is said where the book prints its number', () {
    expect(metInBook(words, 4, 2), contains('Chapter 2'));
    expect(metOnTv(words, 4, 2), contains('Chapter 2'));
    expect(metInSearch(words, 'The Ferry', 1, 2), contains('Chapter 2'));
    expect(metInSearch(words, 'The Ferry', 4, 2), contains('Chapter 2'));
  });

  test('without a printed number only the count is said', () {
    for (final none in [0, null]) {
      for (final said in [
        metInBook(words, 1, none),
        metInBook(words, 4, none),
        metOnTv(words, 1, none),
        metOnTv(words, 4, none),
        metInSearch(words, 'The Ferry', 1, none),
        metInSearch(words, 'The Ferry', 4, none),
      ]) {
        expect(said, isNot(contains('Chapter')));
        expect(said, isNot(contains('0')));
      }
    }
    expect(metInSearch(words, 'The Ferry', 4, 0), 'The Ferry, 4 times so far');
  });
}
