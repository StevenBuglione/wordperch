import 'package:flutter/gestures.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/ui/glass_shadow.dart';
import 'package:wordperch_playground/ui/glass_surface.dart';

import 'support/phone_pages.dart';
import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  test('glass at rest gets a shadow of exactly its size', () {
    for (final (size, radius) in const [
      (Size(62, 62), 31.0),
      (Size(48, 48), 24.0),
      (Size(45, 44), 22.0),
      (Size(120, 53), 26.5),
    ]) {
      expect(GlassShadow.shared(size, radius), (size, radius));
      expect(GlassShadow.even(size, radius), isTrue);
    }
    for (final (size, radius) in const [
      (Size(68.9, 26), 13.0),
      (Size(120, 60), 14.5),
      (Size(44, 44), 21.5),
    ]) {
      expect(GlassShadow.even(size, radius), isFalse);
      expect(GlassShadow.exact(size, radius), (size, radius));
    }
    expect(GlassShadow.shared(const Size(350, 90), 20), (
      const Size(140, 90),
      20.0,
    ));
  });

  test('a shape that changes size shares a few shadows', () {
    final circles = {
      for (var side = 48.0; side <= 62; side += .013)
        GlassShadow.shared(Size.square(side), side / 2),
    };
    expect(circles.length, lessThan(20));
    for (final (size, radius) in circles) {
      expect(size.width, size.height);
      expect(radius, size.width / 2);
    }
    for (var off = -.4; off < .4; off += .009) {
      final (size, _) = GlassShadow.shared(
        Size(90 + off, 48 + off),
        24 + off / 2,
      );
      expect(size.height, 48);
    }
  });

  testWidgets(
    'a pill as wide as its words keeps its own shadow at rest',
    (tester) async {
      await PhoneTour.run(tester, (tour) async {
        final width = ValueNotifier(68.9);
        addTearDown(width.dispose);
        await tour.show(
          Center(
            child: ValueListenableBuilder(
              valueListenable: width,
              builder: (context, wide, _) => GlassSurface(
                radius: 13,
                child: SizedBox(width: wide, height: 26),
              ),
            ),
          ),
        );
        await tour.settle(60);
        expect(tester.binding.hasScheduledFrame, isFalse, reason: 'at rest');
        width.value = 69.2;
        await tester.pump(const Duration(milliseconds: 16));
        width.value = 68.9;
        await tour.settle(4);
        expect(tester.binding.hasScheduledFrame, isFalse, reason: 'at rest');
        expect(GlassShadow.last.width, closeTo(68.9, .001));
        final from = GlassShadow.drawn;
        for (var wide = 69.4; wide < 90; wide += .3) {
          width.value = wide;
          await tester.pump(const Duration(milliseconds: 16));
        }
        expect(GlassShadow.drawn - from, lessThan(12), reason: '69 widths');
        width.value = 82.8;
        await tester.pump(const Duration(milliseconds: 16));
        await tester.pump(const Duration(milliseconds: 16));
        expect(GlassShadow.last.width, closeTo(82.8, .001));
        await tour.settle(4);
        expect(
          tester.binding.hasScheduledFrame,
          isFalse,
          reason: 'painted once',
        );
      }, screen: const Size(402, 874));
    },
    variant: const TargetPlatformVariant({
      TargetPlatform.iOS,
      TargetPlatform.android,
    }),
  );

  for (final name in ['All chats', 'Library']) {
    testWidgets('$name folds its bar without drawing the same shadows again', (
      tester,
    ) async {
      final page = phonePages.firstWhere((page) => page.name == name);
      await PhoneTour.run(
        tester,
        (tour) async {
          await page.open(tour);
          await tour.settle(30);
          Future<int> scrolled(double by) async {
            final from = GlassShadow.drawn;
            for (var i = 0; i < 60; i++) {
              tester.binding.handlePointerEvent(
                PointerScrollEvent(
                  position: const Offset(200, 450),
                  scrollDelta: Offset(0, by),
                ),
              );
              await tester.pump(const Duration(milliseconds: 16));
            }
            return GlassShadow.drawn - from;
          }

          await scrolled(30);
          await scrolled(-30);
          expect(await scrolled(30), 0);
          expect(await scrolled(-30), 0);
          expect(GlassShadow.kept, lessThanOrEqualTo(GlassShadow.most));
        },
        screen: const Size(402, 874),
        state: page.state,
        path: page.path,
        replies: page.replies,
      );
    });
  }
}
