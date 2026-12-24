import 'dart:math' as math;

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/glass_pane.dart';
import 'package:wordperch_playground/ui/growing_glass.dart';

import 'support/phone_tour.dart';

const _frame = Duration(milliseconds: 8);
const _outside = Offset(40, 700);

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> library(
    WidgetTester tester,
    Future<void> Function(PhoneTour tour, Offset button) look,
  ) => PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
    await tour.steps(['Library', 'Books']);
    await tester.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 400)),
    );
    await look(
      tour,
      tester.getCenter(
        find.bySemanticsLabel(RegExp('^More filters')).hitTestable().first,
      ),
    );
  });

  List<Rect> seen(WidgetTester tester) => [
    for (final menu in find.byType(GrowingGlass).evaluate())
      if (tester
              .widget<GlassPane>(
                find
                    .descendant(
                      of: find.byElementPredicate((e) => e == menu),
                      matching: find.byType(GlassPane),
                    )
                    .first,
              )
              .presence!() >
          0)
        (menu.widget as GrowingGlass)
            .shape(menu.size!)
            .outerRect
            .shift(
              (menu.renderObject! as RenderBox).localToGlobal(Offset.zero),
            ),
  ];

  Future<double> follow(
    WidgetTester tester,
    int frames, {
    double most = double.infinity,
  }) async {
    var before = seen(tester).single;
    var fastest = 0.0;
    for (var i = 0; i < frames; i++) {
      await tester.pump(_frame);
      final now = seen(tester).single;
      for (final (a, b) in [
        (before.left, now.left),
        (before.top, now.top),
        (before.right, now.right),
        (before.bottom, now.bottom),
      ]) {
        expect((a - b).abs(), lessThan(most), reason: 'frame $i');
        fastest = math.max(fastest, (a - b).abs());
      }
      before = now;
    }
    return fastest;
  }

  Future<double> alone(WidgetTester tester, PhoneTour tour, Offset at) async {
    await tester.tapAt(at);
    await tester.pump();
    final fastest = await follow(tester, 60);
    await tester.tapAt(_outside);
    await tour.settle();
    return fastest * 1.35;
  }

  testWidgets('a menu caught while it opens turns back without a jump', (
    tester,
  ) async {
    await library(tester, (tour, button) async {
      final most = await alone(tester, tour, button);
      for (final at in [4, 9, 16, 26]) {
        await tester.tapAt(button);
        await tester.pump();
        await follow(tester, at, most: most);
        final before = seen(tester).single;
        await tester.tapAt(_outside);
        await tester.pump();
        final now = seen(tester).single;
        expect(now, rectMoreOrLessEquals(before, epsilon: 1.2));
        await follow(tester, 20, most: most);
        await tour.settle();
        expect(find.byType(GrowingGlass), findsNothing);
      }
    });
  });

  testWidgets('a menu caught while it closes opens again from there', (
    tester,
  ) async {
    await library(tester, (tour, button) async {
      final most = await alone(tester, tour, button);
      for (final at in [3, 8, 15, 28]) {
        await tester.tapAt(button);
        await tour.settle();
        final open = seen(tester).single;
        await tester.tapAt(_outside);
        await tester.pump();
        await follow(tester, at, most: most);
        final before = seen(tester).single;
        await tester.tapAt(button);
        await tester.pump();
        final now = seen(tester).single;
        expect(now, rectMoreOrLessEquals(before, epsilon: 1.2));
        await follow(tester, 40, most: most);
        await tour.settle();
        expect(seen(tester).single, rectMoreOrLessEquals(open, epsilon: .01));
        expect(find.byType(GrowingGlass), findsOneWidget);
        expect(find.text('Author').hitTestable(), findsOneWidget);
        await tester.tapAt(_outside);
        await tour.settle();
        expect(find.byType(GrowingGlass), findsNothing);
      }
    });
  });
}
