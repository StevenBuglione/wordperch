import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/answer_source.dart';
import 'package:wordperch_playground/reader/answers/marks.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/study/book_lines.dart';

void main() {
  const english = ReaderStrings('en'), spanish = ReaderStrings('es');

  test('every study question the server writes has Spanish words', () {
    final guide = File(
      '../../crates/intelligence-api/src/rules/study/guide.rs',
    ).readAsStringSync();
    final asked = [
      for (final m in RegExp(r'(?:=> |Some\()"([^"{]+\?)"').allMatches(guide))
        m[1]!,
    ];
    expect(asked, hasLength(12));
    for (final line in asked) {
      expect(english.asking(line), line);
      expect(spanish.asking(line), isNot(line), reason: line);
      expect(spanish.asking(line), endsWith('?'));
    }
  });

  test('a question an AI wrote and a name stay as they are', () {
    expect(spanish.asking('Why does Mara wait?'), 'Why does Mara wait?');
    expect(
      spanish.asking('Where does Mara first appear?'),
      '¿Dónde aparece Mara por primera vez?',
    );
  });

  test('where a passage stands follows the app, a title does not', () {
    expect(spanish.placed('Chapter 4'), 'Capítulo 4');
    expect(spanish.placed('Chapter 4, The Ferry'), 'Chapter 4, The Ferry');
    expect(spanish.placed('From the book'), 'Del libro');
    expect(english.placed('From the book'), 'From the book');
    final source = AnswerSource.read({'label': 'From the book', 'quote': 'x'});
    expect(spanish.placeOf(source), 'Del libro');
    expect(spanish.markFor([source]), 'Del libro');
  });
}
