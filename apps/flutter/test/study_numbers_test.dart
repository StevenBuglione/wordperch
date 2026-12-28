import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/domain/book_answer.dart';
import 'package:wordperch_playground/domain/study_page.dart';
import 'package:wordperch_playground/reader/chapter_name.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/past_chapter.dart';
import 'package:wordperch_playground/reader/study/book_evidence.dart';
import 'package:wordperch_playground/reader/study/evidence.dart';
import 'package:wordperch_playground/reader/study/place.dart';
import 'package:wordperch_playground/reader/study/recap.dart';

import 'support/phone_tour.dart';

const _words = ReaderStrings('en');

Json _source(int chapter, {String? title, bool highlighted = false}) => {
  'chapter': chapter,
  'chapterTitle': ?title,
  'href': 'file-$chapter',
  'start': 0,
  'end': 19,
  'quote': 'Sana kept the lamp.',
  if (highlighted) 'highlighted': true,
};

StudyPage _page(Json source, {bool? numbered, int upTo = 3}) => StudyPage.read({
  'mode': 'recap',
  'upTo': upTo,
  'numbered': ?numbered,
  'sources': [source],
  'blocks': [
    {
      'kind': 'Recap',
      'text': 'Sana kept it.',
      'sources': [0],
      'ai': true,
    },
  ],
});

BookAnswer _answer(List<int> chapters, int? upTo) => BookAnswer.fromJson({
  'question': 'Who rang?',
  'title': 'The bell',
  'upTo': upTo,
  'chapters': chapters,
  'moments': [
    for (final (i, chapter) in chapters.indexed)
      {
        'label': 'Bell $i',
        'chapter': chapter,
        'quote': 'Jory rang the bell',
        'href': 'file-$i',
        'start': 8,
        'end': 26,
      },
  ],
}, 'Who rang?');

Set<String> _texts(WidgetTester tester) => {
  for (final text in tester.widgetList<Text>(find.byType(Text)))
    text.data ?? text.textSpan?.toPlainText() ?? '',
};

final _counts = RegExp(r'\b(Chapters?|Ch\.) \d');

Future<void> _shows(
  PhoneTour tour,
  WidgetTester tester,
  Widget page, {
  String? said,
  bool numbered = false,
}) async {
  await tour.show(Material(child: SingleChildScrollView(child: page)));
  await tour.settle(10);
  final texts = _texts(tester);
  if (said != null) expect(texts, contains(said));
  if (!numbered) expect(texts.where(_counts.hasMatch), isEmpty);
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  test('A page takes what was read before the first printed chapter', () {
    final page = _page(_source(0, title: 'Preface'));
    expect(page.printed(0), isNull);
    expect(chapterOfSource(_words, page, page.sources.single), 'Preface');
    expect(() => _page(_source(-1)), throwsA(isA<ApiFailure>()));
    expect(() => _page(_source(4)), throwsA(isA<ApiFailure>()));
  });

  test('Only a printed number is said as a number', () {
    final source = _source(2, title: 'Salt & Rope');
    expect(chapterOfSource(_words, _page(_source(2)), _source(2)), 'Chapter 2');
    final page = _page(source, numbered: false);
    expect(chapterOfSource(_words, page, source), 'Salt & Rope');
    expect(chapterOfStudy(_words, page, 2), 'Salt & Rope');
    expect(chapterOfStudy(_words, page, 3), 'This chapter');
    expect(chapterOfSource(_words, page, _source(2)), isNull);
    expect(const PastChapter(4).name(_words), 'This chapter');
    expect(const PastChapter(4, number: 4).name(_words), 'Chapter 4');
  });

  testWidgets('Evidence names its chapter', (tester) async {
    await PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
      for (final (source, numbered, said) in [
        (_source(2), null, 'Chapter 2'),
        (_source(2, highlighted: true), null, 'Chapter 2  ·  Your highlight'),
        (_source(2, title: 'Salt & Rope'), false, 'Salt & Rope'),
        (
          _source(2, title: 'Salt & Rope', highlighted: true),
          false,
          'Salt & Rope  ·  Your highlight',
        ),
        (_source(2, highlighted: true), false, 'Your highlight'),
        (_source(2), false, 'From your reading'),
      ]) {
        await _shows(
          tour,
          tester,
          Evidence(
            _page(source, numbered: numbered),
            source,
            (_) {},
            StudyPlace(),
            key: UniqueKey(),
          ),
          said: said,
          numbered: numbered == null,
        );
      }
    });
  });

  testWidgets('A recap says how far it goes without counting files', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
      Future<void> shows(
        Json scopes,
        String said, {
        int? chapter,
        bool numbered = false,
      }) => _shows(
        tour,
        tester,
        RecapSetup(
          {'mode': 'recap', 'chapter': ?chapter},
          {'upTo': 5, 'people': <String>[], ...scopes},
          (_) {},
          title: 'The Harbor',
          key: UniqueKey(),
        ),
        said: said,
        numbered: numbered,
      );
      Json here(String? title) => {
        'current': {'from': 5, 'to': 5, 'title': ?title},
      };
      const since = {
        'since': {'from': 3, 'to': 5},
      };
      const counted = {'numbered': false};
      await shows(here(null), 'Chapters 1–5', numbered: true);
      await shows(since, 'Chapters 3–5', numbered: true);
      await shows(
        here('Rope'),
        'Chapter 5, ‘Rope’',
        chapter: 5,
        numbered: true,
      );
      await shows(
        here('Chapter 5: Rope'),
        'Chapter 5: Rope',
        chapter: 5,
        numbered: true,
      );
      await shows({...counted, ...here('Rope')}, 'So far');
      await shows({...counted, ...since}, 'Since you last read');
      await shows({...counted, ...here('Rope')}, 'Rope', chapter: 5);
      await shows({...counted, ...here('Rope')}, 'This chapter', chapter: 2);
    });
  });

  testWidgets('An answer about a note names passages, not files', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
      for (final kind in AnswerBlock.values) {
        await _shows(
          tour,
          tester,
          Column(
            children: [
              BookEvidence(
                _answer([1, 2], null),
                kind,
                (_) {},
                key: UniqueKey(),
              ),
              BookSources(_answer([1, 2], null)),
            ],
          ),
          said: switch (kind) {
            AnswerBlock.trail => 'Passage · 2',
            AnswerBlock.compare => 'Earlier',
            AnswerBlock.recall => 'Passage',
            _ => null,
          },
        );
      }
      await _shows(
        tour,
        tester,
        BookEvidence(_answer([0, 2, 2], 3), AnswerBlock.trail, (_) {}),
        said: 'Ch. 2 · 2',
        numbered: true,
      );
      expect(_texts(tester), contains('Passage'));
    });
  });
}
