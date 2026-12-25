import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/held_bar.dart';
import 'package:wordperch_playground/reader/held_card.dart';

import 'support/phone_tour.dart';
import 'support/pill_page.dart';

const _own = 'Where you are, who’s in this scene and what’s still open';

void main() {
  setUpAll(PhoneTour.loadFonts);
  final card = find.byType(HeldCard);

  Future<void> held(
    WidgetTester tester,
    ValueNotifier<String>? about,
    Future<void> Function(PhoneTour tour, PillPage page) body, {
    double textScale = 1,
  }) => PhoneTour.run(
    tester,
    screen: const Size(402, 874),
    textScale: textScale,
    (tour) async {
      final page = PillPage(tour.session, tour.book, about: about);
      await tour.show(page);
      await tour.settle(4);
      final finger = await tester.startGesture(
        tester.getCenter(find.byType(HeldBar)),
      );
      await tester.pump(const Duration(milliseconds: 520));
      await finger.up();
      await tour.settle(12);
      expect(card, findsOneWidget);
      await body(tour, page);
    },
  );

  testWidgets('the row comes first, and a tap closes the card and opens it', (
    tester,
  ) async {
    await held(tester, ValueNotifier(_own), (tour, page) async {
      final row = tester.getCenter(find.text('Catch me up'));
      expect(row.dy, lessThan(tester.getCenter(find.text('Contents')).dy));
      await tester.tapAt(row);
      await tour.settle(12);
      expect(page.caughtUp, [_own]);
      expect(page.chosen, isEmpty);
      expect(page.opened, isEmpty);
      expect(card, findsNothing);
    });
  });

  testWidgets('whichever row is tapped first is the only one that runs', (
    tester,
  ) async {
    await held(tester, ValueNotifier(_own), (tour, page) async {
      final catchUp = tester.getCenter(find.text('Catch me up'));
      final about = tester.getCenter(find.text('About the book'));
      await tester.tapAt(about);
      await tester.pump(const Duration(milliseconds: 40));
      expect(page.opened, hasLength(1));
      expect(card, findsOneWidget);
      await tester.tapAt(catchUp);
      await tester.pump(const Duration(milliseconds: 40));
      expect(page.caughtUp, isEmpty);
      await tour.settle(12);
      expect(card, findsNothing);

      final finger = await tester.startGesture(
        tester.getCenter(find.byType(HeldBar)),
      );
      await tester.pump(const Duration(milliseconds: 520));
      await finger.up();
      await tour.settle(12);
      await tester.tapAt(catchUp);
      await tester.pump(const Duration(milliseconds: 40));
      expect(page.caughtUp, [_own]);
      expect(card, findsOneWidget);
      await tester.tapAt(about);
      await tour.settle(12);
      expect(page.opened, hasLength(1));
      expect(card, findsNothing);
    });
  });

  for (final scale in [1.0, 1.35]) {
    testWidgets('a sentence that arrives late moves nothing at $scale', (
      tester,
    ) async {
      final about = ValueNotifier(_own);
      await held(tester, about, textScale: scale, (tour, page) async {
        final before = tester.getRect(card);
        for (final words in ['Two lines at most.', 'Mara is hiding. ' * 4]) {
          about.value = words.trim();
          await tour.settle(12);
          final shown = scale > 1.3 ? _own : words.trim();
          expect(find.text(shown), findsOneWidget);
          expect(tester.getRect(card), before);
        }
      });
    });
  }

  testWidgets('a book with nothing to catch up on has no such row', (
    tester,
  ) async {
    await held(tester, null, (tour, page) async {
      expect(find.text('Catch me up'), findsNothing);
    });
  });
}
