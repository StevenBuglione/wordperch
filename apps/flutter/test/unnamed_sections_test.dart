import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart' show Json;
import 'package:wordperch_playground/data/offline/saved_copy.dart';
import 'package:wordperch_playground/reader/chapter_name.dart';
import 'package:wordperch_playground/reader/chapter_reading.dart';
import 'package:wordperch_playground/reader/contents/chapter_rows.dart';
import 'package:wordperch_playground/reader/contents/names.dart';
import 'package:wordperch_playground/reader/find_sheet.dart';
import 'package:wordperch_playground/reader/focus/turns.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/past_chapter.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';

import 'support/phone_tour.dart';

const _words = ReaderStrings('en');

final _numbered = RegExp(r'\b(Chapters?|Ch\.) \d');

void _nameless(ReadingSession r) {
  r.contents = [];
  r.sections = [
    for (final (i, section) in r.sections.indexed)
      {
        ...section..remove('title'),
        'chapter': i == 0 ? null : i,
        if (i == 0) 'picture': true else 'opening': 'The tide was out $i…',
      },
  ];
}

List<String> _texts(WidgetTester tester) => [
  for (final text in tester.widgetList<Text>(find.byType(Text)))
    text.data ?? text.textSpan?.toPlainText() ?? '',
];

Future<void> _read(
  WidgetTester tester,
  Future<void> Function(
    PhoneTour tour,
    ReadingSession r,
    LibrarySession session,
  )
  body,
) => PhoneTour.run(tester, screen: const Size(402, 874), novel: SampleNovel(), (
  tour,
) async {
  final session = tour.session;
  await tour.visit(['book', 'test']);
  await tour.settle(20);
  await tour.tapStarting('Resume');
  await tour.settle(40);
  final r = tester.widget<PageBody>(find.byType(PageBody)).reader;
  _nameless(r);
  await body(tour, r, session);
});

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('Every list tells an unnamed section by its own words', (
    tester,
  ) async {
    await _read(tester, (tour, r, session) async {
      final files = r.edition.chapters.length;
      final told = [
        'Picture',
        for (var i = 1; i < files; i++) '“The tide was out $i…”',
      ];
      expect([for (final row in BookNames(r, _words).outline) row.title], told);
      expect([for (final row in chapterListings(_words, r)) row.title], told);
      expect([
        for (var i = 0; i < files; i++) chapterLine(_words, r, (i, 40)),
      ], told);
      expect([
        for (var i = 0; i < files; i++) chapterShort(_words, r, (i, 40)),
      ], told);
      final next = r.nextChapter.section;
      final turn = turnToNext(_words, session, r, pace: 250);
      expect(turn.title, told[next]);
      expect(turn.label, isNull);
      expect(r.chapterEnded, isNull);
      expect(r.musicChapters.map((one) => one.title), [null, ...told.skip(1)]);
      expect(r.pastHere?.name(_words), isNot(matches(_numbered)));
    });
  });

  testWidgets('Contents and Find count no files', (tester) async {
    await _read(tester, (tour, r, _) async {
      r.sections = [
        {...r.sections.first, 'opening': 'The tide was out 0…'}
          ..remove('picture'),
        ...r.sections.skip(1),
      ];
      await tester.tap(find.bySemanticsLabel('More'));
      await tour.settle(40);
      await tester.tap(find.text('Find in book'));
      await tour.settle(40);
      await tester.enterText(find.byType(TextField), 'the');
      await tour.settle(60);
      final found = find.descendant(
        of: find.byType(FindSheet),
        matching: find.textContaining('“The tide was out'),
      );
      expect(found, findsWidgets);
      expect(_texts(tester).where(_numbered.hasMatch), isEmpty);
      Navigator.pop(tester.element(find.byType(FindSheet)));
      await tour.settle(40);
      await tester.tapAt(const Offset(350, 822));
      await tour.settle(12);
      await tour.tap('Contents');
      await tour.settle(20);
      expect(find.text('“The tide was out 2…”'), findsOneWidget);
      expect(_texts(tester).where(_numbered.hasMatch), isEmpty);
    });
  });

  test('A saved book takes how its sections begin, but not for its names', () {
    Json detail({String? title, String? opening, bool listed = false}) => {
      'sections': [
        {'href': 'a', 'title': ?title, 'opening': ?opening},
      ],
      if (listed)
        'contents': [
          {'href': 'a', 'offset': 0, 'title': title, 'depth': 0},
        ],
    };
    expect(beginsSections(detail()), isFalse);
    expect(beginsSections(detail(opening: 'Seven ropes')), isTrue);
    expect(
      chapterNames(detail(opening: 'Seven ropes')),
      isNot(chapterNames(detail())),
    );
  });
}
