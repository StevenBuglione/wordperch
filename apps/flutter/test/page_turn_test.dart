import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/page_layout.dart';
import 'package:wordperch_playground/reader/page_turner.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';

import 'support/phone_tour.dart';

const _turns = ['slide', 'curl', 'fade'];

class _HebrewNovel extends SampleNovel {
  @override
  String text(String title) => List.filled(
    14,
    'המפתח הישן היה עדיין קר. מרה החזיקה אותו קרוב כשירדה בשביל אל המים, '
    'ומנורה אחת נעה בין חלונות הבית שבגדה הרחוקה.',
  ).join('\n\n');
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> read(
    WidgetTester tester,
    String turn,
    Future<void> Function(PhoneTour tour, ReadingSession r) body, {
    SampleNovel? novel,
    Map<String, Object> replies = const {},
  }) => PhoneTour.run(
    tester,
    (tour) async {
      await tour.show(ReadingPage(tour.session, tour.book, null));
      await tour.settle(40);
      await tester.tapAt(const Offset(200, 430));
      await tour.settle(40);
      await body(tour, tester.widget<PageBody>(find.byType(PageBody)).reader);
    },
    screen: const Size(402, 874),
    novel: novel ?? SampleNovel(),
    replies: replies,
    settings: {'reader.turn': turn, 'reader.layout': 'pages'},
  );

  int index(ReadingSession r) => r.pages.current!.indexOf(r.offset);
  double place(WidgetTester tester) =>
      tester.state<PageTurnerState>(find.byType(PageTurner)).position;

  Future<void> drag(
    WidgetTester tester,
    double by, {
    double from = 300,
    bool rest = true,
    int steps = 12,
  }) async {
    final hand = await tester.startGesture(Offset(from, 500));
    var clock = Duration.zero;
    for (var i = 0; i < steps; i++) {
      clock += const Duration(milliseconds: 16);
      await hand.moveBy(Offset(by / steps, 0), timeStamp: clock);
      await tester.pump(const Duration(milliseconds: 16));
    }
    if (rest) {
      for (var i = 0; i < 8; i++) {
        clock += const Duration(milliseconds: 40);
        await hand.moveBy(Offset(i.isEven ? .1 : -.1, 0), timeStamp: clock);
        await tester.pump(const Duration(milliseconds: 40));
      }
    }
    await hand.up(timeStamp: clock);
  }

  for (final turn in _turns) {
    testWidgets('$turn follows a finger, and letting go early goes back', (
      tester,
    ) async {
      await read(tester, turn, (tour, r) async {
        await drag(tester, -120);
        await tour.settle(40);
        expect(index(r), 0);
        expect(place(tester), 0);

        await drag(tester, -270);
        await tour.settle(40);
        expect(index(r), 1);

        await drag(tester, 270, from: 80);
        await tour.settle(40);
        expect(index(r), 0);
      });
    });

    testWidgets('$turn turns the page from the very edge and never leaves the '
        'book', (tester) async {
      await read(tester, turn, (tour, r) async {
        await drag(tester, -270);
        await tour.settle(40);
        expect(index(r), 1);
        await drag(tester, 270, from: 4);
        await tour.settle(40);
        expect(index(r), 0);
        await drag(tester, 270, from: 4);
        await tour.settle(40);
        expect(index(r), 0);
        expect(find.byType(ReadingPage), findsOneWidget);
      });
    });

    testWidgets('$turn can be caught, and two flicks turn two pages', (
      tester,
    ) async {
      await read(tester, turn, (tour, r) async {
        await drag(tester, -90, rest: false, steps: 4);
        await tester.pump(const Duration(milliseconds: 16));
        await tester.pump(const Duration(milliseconds: 48));
        expect(place(tester), isNot(0));
        final hand = await tester.startGesture(const Offset(300, 500));
        await tester.pump();
        final caught = place(tester);
        await tester.pump(const Duration(milliseconds: 200));
        expect(place(tester), caught);
        await hand.up();
        await tour.settle(40);
        expect(index(r), 1);
        expect(place(tester), 0);

        r.seek(0);
        await tour.settle(40);
        for (var i = 0; i < 2; i++) {
          await drag(tester, -90, rest: false, steps: 4);
          await tester.pump(const Duration(milliseconds: 16));
          await tester.pump(const Duration(milliseconds: 48));
        }
        await tour.settle(40);
        expect(index(r), 2);
      });
    });

    testWidgets('$turn crosses chapters with the page already set', (
      tester,
    ) async {
      await read(tester, turn, (tour, r) async {
        final first = r.pages.current!;
        r.seek(first.source.length);
        await tour.settle(40);
        final PageLayout ready = r.beside[1]!;
        await drag(tester, -270);
        await tester.pump(const Duration(milliseconds: 16));
        await tester.pump(const Duration(milliseconds: 16));
        expect((r.section, r.offset), (1, 0));
        expect(identical(r.pages.current, ready), isTrue);
        await tour.settle(40);
        await drag(tester, 270, from: 80);
        await tour.settle(40);
        expect((r.section, index(r)), (0, first.count - 1));
      });
    });
  }

  testWidgets('Edges turn, the middle shows the controls, the text stays', (
    tester,
  ) async {
    await read(tester, 'slide', (tour, r) async {
      await tester.tapAt(const Offset(385, 500));
      await tour.settle(40);
      expect(index(r), 1);
      await tester.tapAt(const Offset(15, 500));
      await tour.settle(40);
      expect(index(r), 0);
      final line = find.textContaining('old iron key', findRichText: true);
      final before = tester.getRect(line.first);
      await tester.tapAt(const Offset(200, 430));
      await tour.settle(40);
      expect(index(r), 0);
      expect(tester.getRect(line.first), before);
    });
  });

  testWidgets('Only turning past the end asks for the chapter to count', (
    tester,
  ) async {
    var asked = 0;
    await read(
      tester,
      'slide',
      (tour, r) async {
        Future<void> wait() async {
          for (var i = 0; i < 12; i++) {
            await tester.pump(const Duration(seconds: 2));
          }
        }

        await r.numbered.open(r.numbered.pageOf(1)!);
        await tour.settle(40);
        await drag(tester, 270, from: 80);
        await tour.settle(40);
        expect(r.section, 0);
        await wait();
        expect(asked, 0);
        await drag(tester, -270);
        await tour.settle(40);
        expect(r.section, 1);
        await wait();
        expect(asked, 1);
        expect(r.completed, isEmpty);
      },
      replies: {
        'editions/test/chapters/complete': () {
          asked++;
          return http.Response(
            '{"error":{"code":"chapter_not_read"}}',
            409,
            headers: {'content-type': 'application/json'},
          );
        },
      },
    );
  });

  testWidgets('A book read from right to left turns the other way', (
    tester,
  ) async {
    await read(tester, 'slide', (tour, r) async {
      await drag(tester, -270);
      await tour.settle(40);
      expect(index(r), 0);
      await drag(tester, 270, from: 80);
      await tour.settle(40);
      expect(index(r), 1);
      await tester.tapAt(const Offset(385, 500));
      await tour.settle(40);
      expect(index(r), 0);
      await tester.tapAt(const Offset(15, 500));
      await tour.settle(40);
      expect(index(r), 1);
    }, novel: _HebrewNovel());
  });

  testWidgets('With Reduce Motion a page fades and never slides', (
    tester,
  ) async {
    tester.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(disableAnimations: true);
    addTearDown(tester.platformDispatcher.clearAccessibilityFeaturesTestValue);
    await read(tester, 'slide', (tour, r) async {
      final hand = await tester.startGesture(const Offset(300, 500));
      for (var i = 0; i < 7; i++) {
        await hand.moveBy(const Offset(-40, 0));
        await tester.pump(const Duration(milliseconds: 16));
        final moved = tester.widgetList<FractionalTranslation>(
          find.descendant(
            of: find.byType(PageTurner),
            matching: find.byType(FractionalTranslation),
          ),
        );
        expect(moved.map((page) => page.translation.dx), everyElement(0));
      }
      expect(place(tester), greaterThan(.4));
      await hand.up();
      await tour.settle(40);
      expect(index(r), 1);
    });
  });

  testWidgets('The first page gives a little and stays', (tester) async {
    await read(tester, 'curl', (tour, r) async {
      await drag(tester, 270, from: 80);
      await tour.settle(40);
      expect((r.section, r.offset), (0, 0));
      expect(place(tester), 0);
    });
  });
}
