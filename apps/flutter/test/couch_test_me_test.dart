import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/test_me.dart';
import 'package:wordperch_playground/reader/test_me/couch/page.dart';

import 'support/couch.dart' show Remote;
import 'support/phone_tour.dart';
import 'support/test_rounds.dart';

Future<void> _open(
  WidgetTester tester,
  Future<void> Function(PhoneTour tour) body, {
  TestRound? round,
  double textScale = 1,
}) => PhoneTour.run(
  tester,
  screen: const Size(1920, 1080),
  tv: true,
  textScale: textScale,
  (tour) async {
    tester.view
      ..padding = FakeViewPadding.zero
      ..viewPadding = FakeViewPadding.zero;
    await tour.show(
      CouchTestPage(
        tour.session,
        tour.book,
        SampleRounds(),
        round ?? sampleRound(),
      ),
    );
    await body(tour);
  },
);

Future<void> _press(PhoneTour tour, Remote key, [int times = 1]) async {
  for (var i = 0; i < times; i++) {
    await tour.tester.sendKeyEvent(key, platform: 'android');
    await tour.settle(4);
  }
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets(
    'The whole round with nothing but the remote',
    (tester) => _open(tester, (tour) async {
      await _press(tour, Remote.arrowDown);
      await _press(tour, Remote.select);
      await tour.settle(34);
      expect(find.text('That’s it'), findsOneWidget);
      await _press(tour, Remote.select);
      await tour.settle();
      expect(find.text('Which chapter is this in?'), findsOneWidget);
      await _press(tour, Remote.arrowRight, 8);
      await _press(tour, Remote.select);
      await tour.settle(34);
      expect(find.text('That’s it'), findsOneWidget);
      expect(find.text('Chapter 20'), findsOneWidget);
      await _press(tour, Remote.select);
      await tour.settle();
      expect(find.text('What came first?'), findsOneWidget);
      await _press(tour, Remote.select, 3);
      await tour.settle(20);
      expect(find.text('Not quite'), findsOneWidget);
      await _press(tour, Remote.select);
      await tour.settle();
      await _press(tour, Remote.select);
      await tour.settle();
      expect(find.text('In the book'), findsOneWidget);
      await _press(tour, Remote.select);
      await tour.settle();
      expect(find.text('Worth another look'), findsOneWidget);
      await _press(tour, Remote.select);
      await tour.settle();
      expect(find.byType(CouchTestPage), findsNothing);
    }),
  );

  testWidgets(
    'Back leaves from any question',
    (tester) => _open(tester, (tour) async {
      await tester.binding.handlePopRoute();
      await tour.settle();
      expect(find.byType(CouchTestPage), findsNothing);
    }),
  );

  testWidgets(
    'Nothing on a TV is smaller than the couch can read',
    (tester) => _open(tester, round: sampleRound(scienceRound), (tour) async {
      void readable() {
        for (final text in tester.widgetList<RichText>(find.byType(RichText))) {
          text.text.visitChildren((span) {
            final size = span.style?.fontSize;
            if (size != null) expect(size, greaterThanOrEqualTo(24));
            return true;
          });
        }
      }

      readable();
      await _press(tour, Remote.select);
      await tour.settle(34);
      readable();
      await _press(tour, Remote.select);
      await tour.settle();
      readable();
    }),
  );

  testWidgets(
    'Larger text still fits',
    (tester) => _open(
      tester,
      textScale: 1.5,
      round: sampleRound(scienceRound),
      (tour) async {
        await _press(tour, Remote.select);
        await tour.settle(34);
        await _press(tour, Remote.arrowDown, 3);
        await _press(tour, Remote.select);
        await tour.settle();
        expect(find.text('Which chapter is this in?'), findsOneWidget);
      },
    ),
  );
}
