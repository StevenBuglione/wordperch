import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/ui/growing_glass.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> menu(
    WidgetTester tester,
    Future<void> Function(
      PhoneTour tour,
      Rect Function() glass,
      List<Object?> taps,
    )
    look,
  ) async {
    final taps = <Object?>[];
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      SystemChannels.platform,
      (call) async {
        if (call.method.startsWith('Haptic')) taps.add(call.arguments);
        return null;
      },
    );
    await PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
      await tour.steps(['Library', 'Books']);
      Rect glass() {
        final found = find.byType(GrowingGlass);
        final shape = tester.widget<GrowingGlass>(found).shape;
        return shape(
          tester.getSize(found),
        ).outerRect.shift(tester.getTopLeft(found));
      }

      final button = find
          .bySemanticsLabel(RegExp('^More filters'))
          .hitTestable()
          .first;
      taps.clear();
      await tester.tap(button);
      await tester.pump();
      await tester.pump();
      await look(tour, glass, taps);
    });
  }

  testWidgets('a menu grows from its button to fit its choices', (
    tester,
  ) async {
    await menu(tester, (tour, glass, taps) async {
      final from = glass();
      expect(from.longestSide, lessThan(120));
      expect(from.top, lessThan(110));
      await tour.settle();
      final open = glass();
      expect(open.width, greaterThan(from.width));
      final first = tester.getRect(find.text('All').hitTestable().last);
      final last = tester.getRect(find.text('Author').hitTestable().last);
      expect(first.top - open.top, inInclusiveRange(8, 40));
      expect(open.bottom - last.bottom, inInclusiveRange(8, 40));
      expect(taps, ['HapticFeedbackType.lightImpact']);
      await tester.tap(find.text('Title').hitTestable());
      await tour.settle();
      expect(find.byType(GrowingGlass), findsNothing);
    });
  });

  testWidgets('with Reduce Motion a menu appears in its place', (tester) async {
    tester.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(reduceMotion: true);
    addTearDown(tester.platformDispatcher.clearAccessibilityFeaturesTestValue);
    await menu(tester, (tour, glass, taps) async {
      final from = glass();
      await tour.settle();
      expect(glass(), from);
    });
  });
}
