import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/last_lines.dart';
import 'package:wordperch_playground/domain/sentences.dart';

List<String> told(String text, int place, {int most = 5}) => [
  for (final at in lastLines(text, place, most: most))
    text.substring(at.start, at.end),
];

void main() {
  test('a sentence ends where the server ends it', () {
    final shared =
        jsonDecode(
              File('../../tests/fixtures/sentences.json').readAsStringSync(),
            )
            as Map<String, dynamic>;
    expect(shortenedWords, shared['shortened']);
    for (var unit = 65; unit <= 90; unit++) {
      final letter = String.fromCharCode(unit);
      final kept = (shared['initials'] as String).contains(letter);
      expect(endsShortened('$letter.'), kept, reason: letter);
    }
    for (final one in (shared['cases'] as List).cast<Map<String, dynamic>>()) {
      expect(sentencesOf(one['text'] as String), one['sentences']);
    }
  });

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
    expect(told(text, place), [
      'The ferry was late.',
      'Mrs. Orme waited on the bank.',
      'She counted the lamps.',
    ]);
    expect(told(text, 0), isEmpty);
    expect(told(text, text.length, most: 2), [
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
