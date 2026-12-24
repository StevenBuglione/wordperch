import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/kit.dart';
import 'package:wordperch_playground/reader/held_bar.dart';
import 'package:wordperch_playground/reader/held_book.dart';
import 'package:wordperch_playground/reader/held_card.dart';
import 'package:wordperch_playground/ui/wp_glyph.dart';

import 'support/phone_tour.dart';
import 'support/pill_page.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  final card = find.byType(HeldCard);

  Future<void> below(
    WidgetTester tester,
    Future<void> Function(PhoneTour tour, PillPage page) body, {
    Size screen = const Size(402, 874),
    double textScale = 1,
  }) =>
      PhoneTour.run(tester, screen: screen, textScale: textScale, (tour) async {
        final page = PillPage(tour.session, tour.book);
        await tour.show(page);
        await tour.settle(4);
        await body(tour, page);
      });

  Future<TestGesture> hold(PhoneTour tour, [Offset by = Offset.zero]) async {
    final finger = await tour.tester.startGesture(
      tour.tester.getCenter(find.byType(HeldBar)) + by,
    );
    await tour.tester.pump(const Duration(milliseconds: 520));
    await tour.settle(8);
    expect(card, findsOneWidget);
    return finger;
  }

  testWidgets('a held pill opens its card downward and stays open', (
    tester,
  ) async {
    await below(tester, (tour, page) async {
      final felt = <Object?>[];
      tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        SystemChannels.platform,
        (call) async {
          if (call.method.startsWith('Haptic')) felt.add(call.arguments);
          return null;
        },
      );
      final pill = tester.getRect(find.byKey(PillPage.pill));
      await (await hold(tour, const Offset(0, 20))).up();
      await tour.settle(8);
      final place = tester.getRect(card);
      expect(place.top, moreOrLessEquals(pill.top, epsilon: .5));
      expect(place.bottom, greaterThan(pill.bottom + 100));
      expect(place.center.dx, moreOrLessEquals(201, epsilon: .5));
      expect(felt, ['HapticFeedbackType.mediumImpact']);
      expect(page.closes.last, isNotNull);
      expect(find.text('Focus'), findsNothing);
      expect(find.text('Bookmark this place'), findsNothing);
      final about = tester.getCenter(find.text('About the book'));
      expect(about.dy, lessThan(tester.getCenter(find.text('Contents')).dy));
      page.closes.last!();
      await tour.settle(8);
      expect(card, findsNothing);
      expect(page.closes.last, isNull);
    });
  });

  testWidgets('one touch slides down from the pill and picks a row', (
    tester,
  ) async {
    await below(tester, (tour, page) async {
      final finger = await hold(tour);
      await finger.moveTo(tester.getCenter(find.text('Contents')));
      await tester.pump();
      await finger.up();
      await tour.settle(8);
      expect(page.chosen, [HeldMove.contents]);
      expect(page.opened, isEmpty);
      expect(card, findsNothing);
    });
  });

  testWidgets('letting go outside leaves the card open until a tap', (
    tester,
  ) async {
    await below(tester, (tour, page) async {
      final finger = await hold(tour);
      await finger.moveTo(tester.getCenter(find.text('Contents')));
      await tester.pump();
      await finger.moveTo(const Offset(200, 700));
      await finger.up();
      await tour.settle(8);
      expect(card, findsOneWidget);
      await tester.tapAt(const Offset(200, 700));
      await tour.settle(8);
      expect(card, findsNothing);
      expect(page.opened, isEmpty);
      expect(page.chosen, isEmpty);
    });
  });

  testWidgets('the title and its row open the book page from the card', (
    tester,
  ) async {
    await below(tester, (tour, page) async {
      for (final name in ['The River Gate', 'About the book']) {
        await (await hold(tour)).up();
        await tour.settle(8);
        final place = tester.getRect(card);
        await tester.tap(find.descendant(of: card, matching: find.text(name)));
        await tour.settle(8);
        expect(card, findsNothing);
        final from = page.opened.last!;
        expect(from.top, moreOrLessEquals(place.top, epsilon: .5));
        expect(from.bottom, moreOrLessEquals(place.bottom, epsilon: .5));
      }
      expect(page.opened, hasLength(2));
      expect(page.chosen, isEmpty);
    });
  });

  testWidgets('the card waits for the book page to cover it', (tester) async {
    await below(tester, (tour, page) async {
      await (await hold(tour)).up();
      await tour.settle(8);
      final place = tester.getRect(card);
      final title = find.descendant(
        of: card,
        matching: find.text('The River Gate'),
      );
      final at = tester.getCenter(title);
      await tester.tapAt(at);
      await tester.pump();
      expect(page.opened, hasLength(1));
      await tester.pump(const Duration(milliseconds: 100));
      expect(tester.getRect(card), place);
      expect(title.hitTestable(), findsNothing);
      await tester.tapAt(at);
      await tester.pump(const Duration(milliseconds: 60));
      expect(card, findsNothing);
      expect(page.opened, hasLength(1));
      expect(page.closes.last, isNull);
    });
  });

  testWidgets('less motion takes the card away at once', (tester) async {
    tester.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(disableAnimations: true);
    addTearDown(tester.platformDispatcher.clearAccessibilityFeaturesTestValue);
    await below(tester, (tour, page) async {
      await (await hold(tour)).up();
      await tour.settle(8);
      await tester.tap(
        find.descendant(of: card, matching: find.text('The River Gate')),
      );
      await tester.pump();
      await tester.pump();
      expect(page.opened, [null]);
      expect(card, findsNothing);
    });
  });

  testWidgets('the icons keep the ink of a light card over a dark page', (
    tester,
  ) async {
    await PhoneTour.run(
      tester,
      screen: const Size(402, 874),
      appearance: 'PAPER',
      (tour) async {
        await tour.show(
          IconTheme(
            data: const IconThemeData(color: Colors.white),
            child: PillPage(tour.session, tour.book),
          ),
        );
        await tour.settle(4);
        await (await hold(tour)).up();
        await tour.settle(8);
        final ink = Tones.of(tester.element(card)).ink;
        for (final mark in [Icons.info_outline, Icons.list]) {
          final glyph = tester.widget<WpGlyph>(
            find.byWidgetPredicate((w) => w is WpGlyph && w.icon == mark),
          );
          expect(glyph.color, ink);
        }
      },
    );
  });

  testWidgets('a drag up closes the card and a drag down leaves it', (
    tester,
  ) async {
    await below(tester, (tour, page) async {
      await (await hold(tour)).up();
      await tour.settle(8);
      final title = find.descendant(
        of: card,
        matching: find.text('The River Gate'),
      );
      await tester.timedDrag(
        title,
        const Offset(0, 90),
        const Duration(milliseconds: 300),
      );
      await tour.settle(8);
      expect(card, findsOneWidget);
      await tester.timedDrag(
        title,
        const Offset(0, -90),
        const Duration(milliseconds: 300),
      );
      await tour.settle(8);
      expect(card, findsNothing);
      expect(page.opened, isEmpty);
    });
  });

  for (final (screen, scale) in [
    (const Size(320, 568), 1.0),
    (const Size(375, 667), 3.1),
  ]) {
    testWidgets('the card stays on a ${screen.width} phone at $scale text', (
      tester,
    ) async {
      await below(tester, screen: screen, textScale: scale, (tour, _) async {
        await (await hold(tour)).up();
        await tour.settle(8);
        final sheet = tester.getRect(
          find.ancestor(of: card, matching: find.byType(Scrollable)).first,
        );
        expect(sheet.bottom, lessThanOrEqualTo(screen.height - 8));
        expect(sheet.left, greaterThan(0));
        expect(sheet.right, lessThan(screen.width));
        await tester.ensureVisible(find.text('Contents'));
        await tour.settle(2);
        expect(find.text('Contents').hitTestable(), findsOneWidget);
      });
    });
  }
}
