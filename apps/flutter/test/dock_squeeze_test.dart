import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/dock_scroll.dart';
import 'package:wordperch_playground/reader/portrait_dock.dart';
import 'package:wordperch_playground/ui/phone_tabs.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> drag(
    WidgetTester tester,
    Future<void> Function(
      PhoneTour tour,
      TestGesture finger,
      Rect Function() bar,
      bool Function() folded,
    )
    look, {
    bool still = false,
  }) async {
    tester.platformDispatcher.accessibilityFeaturesTestValue =
        FakeAccessibilityFeatures(reduceMotion: still);
    addTearDown(tester.platformDispatcher.clearAccessibilityFeaturesTestValue);
    await PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
      await tour.steps(['Library']);
      Rect bar() => tester.getRect(find.byType(PhoneTabs));
      final tabs = tester.element(find.byType(PhoneTabs));
      bool folded() => DockScroll.of(tabs).compact.value;
      final finger = await tester.startGesture(const Offset(200, 600));
      await look(tour, finger, bar, folded);
    });
  }

  testWidgets('the bar shrinks with the finger and then folds', (tester) async {
    await drag(tester, (tour, finger, bar, folded) async {
      final rest = bar();
      await finger.moveBy(const Offset(0, -18));
      await tester.pump();
      expect(bar(), rest);
      await finger.moveBy(const Offset(0, -30));
      await tester.pump();
      final half = bar();
      expect(half.width / rest.width, closeTo(.9775, .002));
      expect(half.center.dx, closeTo(rest.center.dx, .1));
      expect(half.center.dy, closeTo(rest.center.dy, .1));
      await finger.moveBy(const Offset(0, -29));
      await tester.pump();
      expect(folded(), isFalse);
      expect(bar().width / rest.width, closeTo(PortraitDock.squeezed, .002));
      await finger.moveBy(const Offset(0, -2));
      expect(folded(), isTrue);
      await finger.up();
      await tour.settle();
      expect(bar().width, closeTo(rest.width, .1));
    });
  });

  testWidgets('it eases back when the finger lifts early', (tester) async {
    await drag(tester, (tour, finger, bar, folded) async {
      final rest = bar();
      await finger.moveBy(const Offset(0, -48));
      await tester.pump();
      final pressed = bar();
      await finger.up();
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 60));
      expect(bar().width, inExclusiveRange(pressed.width, rest.width));
      await tour.settle();
      expect(folded(), isFalse);
      expect(bar().width, closeTo(rest.width, .1));
    });
  });

  testWidgets('with Reduce Motion it keeps its size', (tester) async {
    await drag(tester, still: true, (tour, finger, bar, folded) async {
      final rest = bar();
      await finger.moveBy(const Offset(0, -60));
      await tester.pump();
      expect(bar(), rest);
      await finger.up();
      await tour.settle();
    });
  });
}
