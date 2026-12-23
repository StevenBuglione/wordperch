import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/spoken_quote.dart';

void main() {
  test('a passage is set apart as soon as it is long enough', () {
    const said = 'It says “Only the river had changed that day.” Then more.';
    expect(spokenQuote(said), (
      before: 'It says',
      quote: 'Only the river had changed that day.',
      after: 'Then more.',
    ));
    expect(spokenQuote('It says “Only the river had changed').after, '');
    expect(spokenQuote('It says “Only the').quote, '');
  });

  test('a short quoted word stays in the sentence', () {
    const said = 'She calls it “home” and means it.';
    expect(spokenQuote(said), (before: said, quote: '', after: ''));
  });

  test('words are revealed whole', () {
    expect(wordsUpTo('One two  three', 2), 'One two');
    expect(wordsUpTo('One two', 9), 'One two');
    expect(wordsUpTo('One', 0), '');
    expect(wordsIn(' One two  three '), 3);
  });
}
