import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/last_lines.dart';
import 'package:wordperch_playground/domain/sentences.dart';

void main() {
  test('a title or an initial never ends a sentence', () {
    expect(
      sentencesOf(
        'Mr. Pell met Mrs. Orme at St. Anne’s. Dr. Vane and J. Marsh came '
        'later. “Who is it?” asked Col. Reed. Nobody knew.',
      ),
      [
        'Mr. Pell met Mrs. Orme at St. Anne’s.',
        'Dr. Vane and J. Marsh came later.',
        '“Who is it?” asked Col. Reed.',
        'Nobody knew.',
      ],
    );
    expect(sentencesOf('So am I, I think. We left at once.'), [
      'So am I, I think.',
      'We left at once.',
    ]);
  });

  test('only whole sentences before the place are told, headings left out', () {
    const text =
        'CHAPTER II.\n\nThe ferry was late. Mrs. Orme waited on the bank.\n\n'
        'She counted the lamps. Then Mr. Pell called her name.';
    final place = text.indexOf('Pell');
    expect(lastLines(text, place), [
      'The ferry was late.',
      'Mrs. Orme waited on the bank.',
      'She counted the lamps.',
    ]);
    expect(lastLines(text, 0), isEmpty);
    expect(lastLines(text, text.length, most: 2), [
      'She counted the lamps.',
      'Then Mr. Pell called her name.',
    ]);
  });

  test('long sentences leave room for fewer lines, and one is always kept', () {
    final long = 'A${' word' * 90}.';
    expect(lastLines('$long $long $long', 5000), hasLength(1));
    expect(unhurried(long), greaterThan(unhurried('A word.')));
  });
}
