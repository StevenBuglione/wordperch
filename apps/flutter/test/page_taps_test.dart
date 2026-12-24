import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/page_turner.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  const ahead = Offset(330, 500), behind = Offset(40, 500);
  const frame = Duration(milliseconds: 16);

  Future<void> read(
    WidgetTester tester,
    String turn,
    Future<void> Function(PhoneTour tour, ReadingSession r) body, {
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
    novel: SampleNovel(),
    replies: replies,
    settings: {'reader.turn': turn, 'reader.layout': 'pages'},
  );

  int index(ReadingSession r) => r.pages.current!.indexOf(r.offset);
  double place(WidgetTester tester) =>
      tester.state<PageTurnerState>(find.byType(PageTurner)).position;
  Finder close() => find.byWidgetPredicate(
    (w) => w is Semantics && w.properties.label == 'Close book',
  );

  Future<void> flick(WidgetTester tester, double by, double from) async {
    final hand = await tester.startGesture(Offset(from, 500));
    var clock = Duration.zero;
    for (var i = 0; i < 4; i++) {
      clock += frame;
      await hand.moveBy(Offset(by / 4, 0), timeStamp: clock);
      await tester.pump(frame);
    }
    await hand.up(timeStamp: clock);
  }

  Future<void> tap(WidgetTester tester, Offset place) async {
    await tester.tapAt(place);
    await tester.pump(frame);
    await tester.pump(frame);
  }

  for (final turn in ['slide', 'curl', 'fade']) {
    testWidgets('$turn: a tap turns at once, and every fast tap counts', (
      tester,
    ) async {
      await read(tester, turn, (tour, r) async {
        await tap(tester, ahead);
        expect(index(r), 1);
        expect(place(tester), 0);
        await tap(tester, behind);
        expect(index(r), 0);
        expect(place(tester), 0);

        r.seek(0);
        await tour.settle(120);
        final trail = <(int, int)>[(r.section, r.offset)];
        for (var i = 0; i < 10; i++) {
          await tester.tapAt(ahead);
          await tester.pump(frame);
        }
        await tour.settle(60);
        final there = (r.section, r.offset);
        expect(r.section, greaterThan(0));
        r.load(0, 0).ignore();
        await tour.settle(120);
        for (var i = 0; i < 10; i++) {
          await tap(tester, ahead);
          await tour.settle(60);
          trail.add((r.section, r.offset));
        }
        expect(trail.toSet(), hasLength(11));
        expect(there, trail.last);

        for (var i = 0; i < 10; i++) {
          await tester.tapAt(behind);
          await tester.pump(frame);
        }
        await tour.settle(60);
        expect((r.section, r.offset), (0, 0));
        await tap(tester, behind);
        expect((r.section, r.offset), (0, 0));
      });
    });

    testWidgets('$turn: turning back works in every way turning ahead does', (
      tester,
    ) async {
      await read(tester, turn, (tour, r) async {
        await r.load(1, 0);
        await tour.settle(120);
        final last = r.beside[0]!.page(r.beside[0]!.source.length).start;
        final second = r.pages.current!.startOf(1);

        final hand = await tester.startGesture(const Offset(2, 500));
        var clock = Duration.zero;
        for (var i = 0; i < 10; i++) {
          clock += const Duration(milliseconds: 40);
          await hand.moveBy(const Offset(12, 0), timeStamp: clock);
          await tester.pump(const Duration(milliseconds: 40));
        }
        expect(place(tester), inExclusiveRange(-.5, -.1));
        clock += const Duration(milliseconds: 400);
        await hand.moveBy(const Offset(.1, 0), timeStamp: clock);
        await hand.up(timeStamp: clock);
        await tour.settle(40);
        expect((r.section, r.offset, place(tester)), (1, 0, 0));

        await flick(tester, 90, 2);
        await tour.settle(40);
        expect((r.section, r.offset), (0, last));
        expect(find.byType(ReadingPage), findsOneWidget);

        await tap(tester, ahead);
        await tour.settle(40);
        if (r.section == 0) await tap(tester, ahead);
        await tour.settle(40);
        r.seek(second);
        await tour.settle(120);
        for (var i = 0; i < 2; i++) {
          await flick(tester, 90, 80);
          await tester.pump(frame);
          await tester.pump(const Duration(milliseconds: 48));
        }
        await tour.settle(40);
        expect((r.section, r.offset), (0, last));

        await flick(tester, 90, 80);
        await tester.pump(frame);
        await tester.pump(const Duration(milliseconds: 48));
        expect(place(tester), isNot(0));
        final held = r.offset;
        final caught = await tester.startGesture(const Offset(80, 500));
        await tester.pump();
        final at = place(tester);
        await tester.pump(const Duration(milliseconds: 200));
        expect(place(tester), at);
        await caught.up();
        await tour.settle(40);
        expect((r.offset, place(tester)), (held, 0));
      });
    });
  }

  testWidgets('A tap that turns the page puts the controls away', (
    tester,
  ) async {
    await read(tester, 'slide', (tour, r) async {
      await tester.tapAt(const Offset(200, 430));
      await tour.settle(40);
      expect(close().hitTestable(), findsOneWidget);
      await tap(tester, ahead);
      expect(index(r), 1);
      await tour.settle(40);
      expect(close().hitTestable(), findsNothing);
      await tester.tapAt(const Offset(170, 430));
      await tour.settle(40);
      expect(index(r), 1);
      expect(close().hitTestable(), findsOneWidget);
    });
  });

  testWidgets('A tap during a flick is one more page, not a lost one', (
    tester,
  ) async {
    await read(tester, 'slide', (tour, r) async {
      await flick(tester, -90, 300);
      await tester.pump(const Duration(milliseconds: 48));
      await tap(tester, ahead);
      await tour.settle(40);
      expect(index(r), 2);
    });
  });

  testWidgets('A tap beside picked words lets them go and turns nothing', (
    tester,
  ) async {
    await read(tester, 'slide', (tour, r) async {
      await tester.longPressAt(const Offset(330, 420));
      await tour.settle(20);
      await tester.tapAt(const Offset(330, 700));
      await tour.settle(40);
      expect(r.offset, 0);
    });
  });

  testWidgets('Only turning ahead asks, and fast taps claim no reading', (
    tester,
  ) async {
    var asked = 0, started = 0;
    await read(
      tester,
      'slide',
      (tour, r) async {
        await tour.settle(120);
        final before = started;
        for (var i = 0; i < 10; i++) {
          await tester.tapAt(ahead);
          await tester.pump(frame);
        }
        final crossed = r.section;
        expect(crossed, greaterThan(0));
        for (var i = 0; i < 10; i++) {
          await tester.tapAt(behind);
          await tester.pump(frame);
        }
        expect((r.section, r.offset), (0, 0));
        expect(started, before);
        await tour.settle(200);
        expect(r.completed, isEmpty);
        expect(asked, crossed);

        await r.load(1, 0);
        await tour.settle(120);
        await tap(tester, behind);
        await tour.settle(200);
        expect(r.section, 0);
        await tap(tester, behind);
        await tour.settle(200);
        expect(asked, crossed);
        expect(r.completed, isEmpty);
      },
      replies: {
        'editions/test/read-ranges/writer': () {
          started++;
          return null;
        },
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

  testWidgets('A screen reader has next and previous by name', (tester) async {
    final semantics = tester.ensureSemantics();
    await read(tester, 'slide', (tour, r) async {
      final labels = <String>{};
      for (final widget in tester.widgetList<Semantics>(
        find.byType(Semantics),
      )) {
        labels.addAll(
          (widget.properties.customSemanticsActions ?? const {}).keys.map(
            (action) => action.label ?? '',
          ),
        );
      }
      expect(labels, containsAll(['Next page', 'Previous page']));
    });
    semantics.dispose();
  });
}
