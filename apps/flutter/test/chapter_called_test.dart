import 'dart:async';
import 'dart:convert';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/kit.dart';
import 'package:wordperch_playground/reader/chapter_name.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/reader/xray.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';

import 'support/phone_tour.dart';

const _pictures = String.fromEnvironment('PICTURES');
const _words = ReaderStrings('en');

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> read(
    WidgetTester tester,
    Future<void> Function(PhoneTour tour, ReadingSession r) body, {
    Map<String, Object> replies = const {},
  }) => PhoneTour.run(
    tester,
    (tour) async {
      await tour.show(ReadingPage(tour.session, tour.book, null));
      await tour.settle(40);
      await body(tour, tester.widget<PageBody>(find.byType(PageBody)).reader);
    },
    screen: const Size(402, 874),
    novel: SampleNovel(),
    replies: replies,
  );

  Future<void> picture(PhoneTour tour, String name) async {
    if (_pictures.isNotEmpty) await tour.photograph('$_pictures/$name.png');
  }

  testWidgets('A passage is named by its place in the open book', (
    tester,
  ) async {
    await read(tester, (tour, r) async {
      String of(String href) => chapterOfPassage(_words, r, {
        'chapter': 41,
        'href': href,
        'start': 3,
      });
      expect(of('a'), 'The Crossing');
      expect(of('g'), 'The Second Map');
      expect(of('gone'), 'Chapter 41');
    });
  });

  testWidgets('X-Ray’s passages say the chapter’s name', (tester) async {
    await read(
      tester,
      (tour, r) async {
        final page = find.byType(ReadingPage);
        final open = tester.widget<ReadingPage>(page);
        unawaited(
          openXray(
            tester.element(page),
            open.session,
            open.book,
            r,
            name: 'Mara',
          ),
        );
        await tour.settle(80);
        await picture(tour, 'xray-named');
        expect(find.text('The House on the Far Bank'), findsOneWidget);
        expect(find.text('Chapter 2'), findsNothing);
        expect(
          find.bySemanticsLabel('The House on the Far Bank, 2 mentions'),
          findsOneWidget,
        );
        expect(find.text('2'), findsNothing);
        Color bar(String label) {
          final box = tester.widget<Container>(
            find.descendant(
              of: find.byWidgetPredicate(
                (one) => one is Semantics && one.properties.label == label,
              ),
              matching: find.byType(Container),
            ),
          );
          return (box.decoration! as BoxDecoration).color!;
        }

        expect(bar('The Crossing, One mention'), gold);
        expect(bar('The House on the Far Bank, 2 mentions'), isNot(gold));
      },
      replies: {
        'books/test/xray/person': {
          'name': 'Mara',
          'kind': 'person',
          'upTo': 3,
          'total': 4,
          'chapters': [1, 2, 1],
          'connections': <Json>[],
          'moments': [
            {
              'chapter': 2,
              'quote': 'Mara held it close as she walked down the path.',
              'href': 'b',
              'start': 60,
              'end': 107,
            },
          ],
        },
      },
    );
  });

  testWidgets('A place read further elsewhere isn’t called by a bare name', (
    tester,
  ) async {
    Json? further;
    await read(
      tester,
      (tour, r) async {
        further = {
          'href': 'b',
          'offset': 900,
          'revision': 9,
          'editionId': 'sample-0',
        };
        await r.stopped.lookElsewhere();
        await tour.settle(20);
        await picture(tour, 'further-named');
        expect(r.stopped.further, isNotNull);
        expect(find.text('Go to your place on another device'), findsOneWidget);
        further = {...?further, 'href': 'f', 'offset': 10};
        await r.stopped.lookElsewhere();
        await tour.settle(20);
        await picture(tour, 'further-short');
        expect(find.text('Go to your place on another device'), findsOneWidget);
        expect(find.textContaining('Jory, from'), findsNothing);
      },
      replies: {
        '*': (http.BaseRequest asked) => switch (further) {
          final there? when asked.url.path.endsWith('/progress') =>
            http.Response(
              jsonEncode(there),
              200,
              headers: {'content-type': 'application/json'},
            ),
          _ => null,
        },
      },
    );
  });
}
