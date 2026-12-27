import 'package:flutter/gestures.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'support/front_library.dart';
import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final from in const [4.0, 8.0, 11.0]) {
    testWidgets('the bar moves the books when pulled $from from the edge', (
      tester,
    ) async {
      await PhoneTour.run(
        tester,
        screen: const Size(1440, 900),
        browser: true,
        replies: {'*': FrontServer(FrontServer.shelf(120)).call},
        (tour) async {
          await tour.visit(['library', 'all']);
          await tour.settle(20);
          final list = find.byType(CustomScrollView).hitTestable().first;
          final place = tester
              .state<ScrollableState>(
                find
                    .descendant(of: list, matching: find.byType(Scrollable))
                    .first,
              )
              .position;
          final mouse = await tester.createGesture(
            kind: PointerDeviceKind.mouse,
          );
          await mouse.addPointer(location: const Offset(700, 450));
          await tester.sendEventToBinding(
            const PointerScrollEvent(
              position: Offset(700, 450),
              scrollDelta: Offset(0, 40),
            ),
          );
          await tour.settle();
          await mouse.moveTo(Offset(1440 - from, 130));
          await tour.settle();
          final before = place.pixels;
          await mouse.down(Offset(1440 - from, 130));
          await tester.pump(const Duration(milliseconds: 60));
          for (var i = 1; i < 11; i++) {
            await mouse.moveTo(Offset(1440 - from, 130 + i * 20));
            await tester.pump(const Duration(milliseconds: 16));
          }
          await mouse.up();
          await tour.settle();
          expect(place.pixels, greaterThan(before + 1000));
        },
      );
    }, variant: TargetPlatformVariant.only(TargetPlatform.linux));
  }
}
