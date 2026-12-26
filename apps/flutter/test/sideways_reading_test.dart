import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/corners/room.dart';
import 'package:wordperch_playground/reader/focus/transport.dart';
import 'package:wordperch_playground/reader/reading_dock.dart';
import 'package:wordperch_playground/ui/glass_pane.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final view in const ['Page', 'Listen', 'Focus']) {
    testWidgets(
      '$view held sideways has its four glass buttons clear of the camera',
      (tester) => PhoneTour.run(tester, screen: const Size(874, 402), (
        tour,
      ) async {
        await tour.visit(['reader', 'test']);
        if (view != 'Page') await tour.steps(['Reading mode', view]);
        for (final (name, onTheLeft) in const [
          ('Close book', true),
          ('Add bookmark', false),
          ('Reading mode', true),
          ('More', false),
        ]) {
          final button = find.bySemanticsLabel(RegExp('^$name')).hitTestable();
          expect(button, findsOneWidget, reason: name);
          final place = tester.getRect(button);
          expect(place.size, const Size.square(CornerRoom.size));
          if (onTheLeft) {
            expect(place.left, 59, reason: name);
          } else {
            expect(place.right, 874 - 59, reason: name);
          }
        }
        expect(find.byType(GlassPane), findsWidgets);
        expect(find.byType(ReadingDock), findsNothing);
        expect(find.byType(FocusTransport), findsNothing);
      }),
    );
  }
}
