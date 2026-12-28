import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/notes/detail.dart';
import 'package:wordperch_playground/reader/study/evidence.dart';
import 'package:wordperch_playground/reader/study/layout.dart';
import 'package:wordperch_playground/reader/study/surface.dart';
import 'package:wordperch_playground/ui/glass_surface.dart';
import 'package:wordperch_playground/ui/riding_title.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> explain(
    WidgetTester tester,
    Size screen,
    Future<void> Function(PhoneTour tour) body, {
    double text = 1,
  }) => PhoneTour.run(tester, screen: screen, textScale: text, (tour) async {
    await tour.visit(['notebook']);
    final all = find.text('All highlights and notes');
    if (all.evaluate().isEmpty) {
      final wide = find.descendant(
        of: find.byKey(const PageStorageKey('wide notebook')),
        matching: find.byType(Scrollable),
      );
      final upright = find.byWidgetPredicate(
        (one) => one is Scrollable && one.axis == Axis.vertical,
      );
      await tester.scrollUntilVisible(
        all,
        80,
        scrollable: (wide.evaluate().isEmpty ? upright : wide).first,
      );
    }
    await tour.tap('All highlights and notes');
    await tour.tap('The missing bridge');
    await tour.tap('Explain');
    await tour.settle();
    await body(tour);
  });

  ScrollPosition page(WidgetTester tester) => tester
      .state<ScrollableState>(
        find
            .descendant(
              of: find.byType(StudySurface),
              matching: find.byType(Scrollable),
            )
            .first,
      )
      .position;

  double shown(WidgetTester tester, Finder words) => tester
      .widgetList<Opacity>(
        find.ancestor(of: words, matching: find.byType(Opacity)),
      )
      .fold(1, (all, one) => all * one.opacity);

  for (final size in const [Size(1194, 600), Size(1440, 600)]) {
    testWidgets('the wide title gives way to the page at $size', (
      tester,
    ) async {
      await explain(tester, size, (tour) async {
        final strip = find.descendant(
          of: find.byType(NoteDetail),
          matching: find.text('Practice'),
        );
        final bar = find.descendant(
          of: find.byType(NoteDetail),
          matching: find.byType(RidingBar),
        );
        final title = find.descendant(
          of: bar,
          matching: find.text(tour.book.title),
        );
        final small = find.descendant(
          of: find.byType(SettledTitle),
          matching: find.text(tour.book.title),
        );
        expect(title, findsOneWidget);
        expect(small, findsOneWidget);
        expect(shown(tester, title), 1);
        expect(shown(tester, small), 0);
        final before = tester.getRect(strip).top;
        final position = page(tester);
        position.jumpTo(position.maxScrollExtent);
        await tour.settle();
        expect(shown(tester, title), 0);
        expect(shown(tester, small), 1);
        final after = tester.getRect(strip).top;
        expect(after, lessThan(before - 50));
        expect(after, greaterThan(tester.getRect(small).bottom));
        await tester.tap(strip);
        await tour.settle();
        expect(shown(tester, title), 1);
        expect(tester.getRect(strip).top, before);
      });
    });
  }

  for (final (size, scale) in const [
    (Size(1194, 834), 1.35),
    (Size(1194, 834), 1.9),
    (Size(1440, 900), 1.9),
  ]) {
    testWidgets('larger text stays clear of the wide bar at $size, $scale', (
      tester,
    ) async {
      await explain(tester, size, text: scale, (tour) async {
        final position = page(tester);
        position.jumpTo(position.maxScrollExtent);
        await tour.settle();
        final small = find.descendant(
          of: find.byType(SettledTitle),
          matching: find.text(tour.book.title),
        );
        if (small.evaluate().isEmpty) {
          expect(find.text('Library').hitTestable(), findsOneWidget);
          return;
        }
        expect(scale, lessThan(1.9));
        final title = tester.getRect(small);
        final beside = [
          for (final glass in find.byType(GlassSurface).evaluate())
            tester.getRect(find.byElementPredicate((one) => one == glass)),
        ].where((glass) => (glass.center.dy - title.center.dy).abs() < 8);
        expect(shown(tester, small), 1);
        expect(beside.length, greaterThanOrEqualTo(2));
        for (final glass in beside) {
          debugPrint('T $title G $glass');
          expect(title.overlaps(glass), isFalse);
        }
      });
    });
  }

  testWidgets('the phone shows the whole passage card without scrolling', (
    tester,
  ) async {
    await explain(tester, const Size(402, 874), (tour) async {
      final card = tester.getRect(find.byType(Evidence));
      expect(card.bottom, lessThan(874 - 34));
      final rows = find.byType(OptionsRow);
      expect(rows, findsWidgets);
      for (final row in rows.evaluate()) {
        final chips = find.descendant(
          of: find.byElementPredicate((one) => one == row),
          matching: find.byType(ChoiceChip),
        );
        expect({
          for (var i = 0; i < chips.evaluate().length; i++)
            tester.getRect(chips.at(i)).top,
        }, hasLength(1));
      }
      await tester.dragFrom(
        tester.getCenter(find.widgetWithText(ChoiceChip, 'Simplify')),
        const Offset(-600, 0),
      );
      await tour.settle();
      final last = find.widgetWithText(ChoiceChip, 'Terms');
      expect(tester.getRect(last).right, closeTo(402 - 16, 1));
      await tester.tap(last);
      await tour.settle();
      expect(tester.widget<ChoiceChip>(last).selected, isTrue);
      expect(tester.getRect(last).right, lessThanOrEqualTo(402 - 15));
    });
  });
}
