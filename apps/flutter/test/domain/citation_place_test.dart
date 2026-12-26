import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/answer_source.dart';
import 'package:wordperch_playground/reader/answers/marks.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';

String _place(String language, {int? chapter, String? title, String? label}) =>
    ReaderStrings(language).placeOf(
      AnswerSource.read({
        'label': label ?? 'Chapter $chapter',
        'chapter': chapter,
        'chapterTitle': ?title,
        'quote': 'gulls',
      }),
    );

void main() {
  test('a citation says the name of its chapter once', () {
    expect(
      _place('en', chapter: 7, title: 'The Oiled Gate'),
      'Chapter 7, The Oiled Gate',
    );
    expect(_place('en', chapter: 7, title: 'VII.'), 'Chapter 7');
    expect(
      _place('en', chapter: 7, title: 'Chapter 7: The Oiled Gate'),
      isNot(contains('Chapter 7, Chapter 7')),
    );
    expect(_place('es', chapter: 7), 'Capítulo 7');
  });

  test('a part without a printed number is never given one', () {
    expect(
      _place('en', title: 'Interlude', label: 'From the book'),
      'Interlude',
    );
    expect(_place('en', label: 'From the book'), 'From the book');
  });
}
