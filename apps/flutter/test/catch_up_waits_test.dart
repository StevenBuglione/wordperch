import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/ui/catch_up/leaf.dart';

import 'support/phone_tour.dart';
import 'support/plain_titles.dart';
import 'support/return_page.dart';
import 'support/tv_sofa.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);
  SampleReturns weeks() => SampleReturns(away: const Duration(days: 43));

  for (final screen in const [
    Size(402, 874),
    Size(834, 1194),
    Size(1194, 834),
    Size(1440, 900),
  ]) {
    testWidgets('opening the book after weeks asks nothing at '
        '${screen.width.round()} × ${screen.height.round()}', (tester) async {
      final returns = weeks();
      await returning(tester, returns, screen: screen, (tour, r) async {
        await tour.settle(900);
        expect(returns.looked, greaterThan(0));
        expect(returns.asked, isEmpty);
        final leaf = tester.getRect(find.byType(CatchUpLeaf));
        expect(leaf.width, screen.width < 600 ? screen.width - 20 : 560);
        expect(leaf.center.dx, moreOrLessEquals(screen.width / 2));
        expect(plainTitles(tester), isEmpty);
      });
    });
  }

  testWidgets(
    'the TV shows where the reader stopped, and asks nothing on Home, '
    'on the book or while reading',
    (tester) async {
      await PhoneTour.run(
        tester,
        screen: tvScreen,
        edges: FakeViewPadding.zero,
        tv: true,
        state: 'returning',
        (tour) async {
          final asked = tour.library.returns!.asked;
          await tour.settle(300);
          expect(
            find.textContaining(
              'Only the river had changed.',
              findRichText: true,
              skipOffstage: false,
            ),
            findsAtLeast(1),
          );
          expect(asked, isEmpty);
          await tour.visit(['book', tour.book.id]);
          await tour.settle(300);
          expect(asked, isEmpty);
          await tour.visit(['reader', tour.book.id]);
          await tour.settle(600);
          expect(find.byType(ReadingPage), findsOneWidget);
          expect(asked, isEmpty);
        },
      );
    },
  );
}
