import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/browse.dart';
import 'package:wordperch_playground/data/location.dart';
import 'package:wordperch_playground/reader/chapter_name.dart';
import 'package:wordperch_playground/reader/debrief.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/past_chapter.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/reading_session.dart';

import 'support/phone_tour.dart';

const _words = ReaderStrings('en');

Future<void> _open(
  WidgetTester tester,
  Future<void> Function(
    PhoneTour tour,
    ReadingSession r,
    LibrarySession session,
  )
  body,
) => PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
  final session = tour.session;
  await tour.show(ReadingPage(session, tour.book, null));
  await tour.settle(40);
  final r = tester.widget<PageBody>(find.byType(PageBody)).reader;
  await body(tour, r, session);
});

List<Json> _printed(ReadingSession r) {
  final [first, second, ...] = r.edition.chapters;
  Json row(String title, int? number, String href, int offset) => {
    'title': title,
    'number': number,
    'href': href,
    'offset': offset,
    'listed': true,
  };
  return [
    row('Chapter 5', 5, first, 0),
    row('Chapter 6', 6, first, 400),
    row('An Interlude', null, second, 300),
  ];
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('Look back takes the printed chapter and where it is', (
    tester,
  ) async {
    await _open(tester, (tour, r, session) async {
      final [first, second, ...] = r.edition.chapters;
      r.sections = [
        for (final (i, href) in r.edition.chapters.indexed)
          {'href': href, 'chapter': i + 1, 'length': 900, 'words': 150},
      ];
      expect(r.pastAt(1, 10), const PastChapter(2));
      expect((r.pastAt(1, 10)!.number, r.pastAt(1, 10)!.at), (null, null));
      expect(r.pastAt(1, 10)!.asked, 2);
      expect(r.pastAt(1, 10)!.name(_words), _words.studyRecapScopeChapter);

      r.chapters.told = _printed(r);
      final crossed = r.pastAt(1, 10)!;
      expect((crossed.filed, crossed.number, crossed.asked), (2, 6, 6));
      expect((crossed.at, crossed.name(_words)), ((second, 10), 'Chapter 6'));
      expect(r.pastAt(0, 20)!.name(_words), 'Chapter 5');
      expect(r.pastAt(1, 310)!.name(_words), 'An Interlude');
      expect(r.pastAt(1, 310)!.number, isNull);

      final link = crossed.location('b', _words);
      final opened = PastChapter.linked(ReaderLocation.parse(link.hash).parts)!;
      expect((opened, opened.name(_words)), (crossed, 'Chapter 6'));
      final counted = PastChapter.linked(['debrief', 'b', '3'])!;
      expect((counted.filed, counted.number), (3, null));
      expect(PastChapter.linked(['debrief', 'b', 'x']), isNull);

      await tour.show(Debrief(session, tour.book, crossed, (_, _) {}));
      await tour.settle(20);
      expect(find.textContaining('Chapter 6'), findsWidgets);
      expect(find.textContaining('Chapter 2'), findsNothing);
      expect(first, isNot(second));
    });
  });

  testWidgets('A server that knows no printed chapters is not asked for one', (
    tester,
  ) async {
    await _open(tester, (tour, r, _) async {
      r.contents = [
        for (final row in _printed(r).take(2)) {...row, 'depth': 0},
      ];
      r.sections = [
        for (final (i, href) in r.edition.chapters.indexed)
          {'href': href, 'chapter': i + 1, 'length': 900, 'words': 150},
      ];
      expect(r.printed, isNotNull);
      expect(r.pastAt(0, 20), isNull);
    });
  });

  testWidgets('No file number stands in before the book is known', (
    tester,
  ) async {
    await _open(tester, (tour, r, _) async {
      r
        ..contents = []
        ..sections = [];
      await r.load(2, 0);
      expect(chapterLine(_words, r), isNull);
    });
  });

  test('The place goes along only where there is one', () async {
    final asked = <Uri>[];
    final api = Api(
      Uri.parse('https://reader.invalid'),
      client: MockClient((request) async {
        asked.add(request.url);
        return http.Response(
          '{"chapter":1,"moments":[],"met":[],"notes":0}',
          200,
        );
      }),
    );
    await Browse(api).debrief('b', 2);
    await Browse(api).debrief('b', 2, ('second', 10));
    expect(asked.map((url) => url.queryParameters), [
      {'chapter': '2'},
      {'chapter': '2', 'href': 'second', 'at': '10'},
    ]);
    api.close();
  });
}
