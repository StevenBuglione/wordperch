import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/corners/middles.dart';
import 'package:wordperch_playground/reader/focus/first_time.dart';
import 'package:wordperch_playground/reader/focus/pace_ruler.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (screen, scale) in const [
    (Size(834, 1194), 1.0),
    (Size(1194, 834), 1.0),
    (Size(1440, 900), 1.0),
    (Size(1194, 834), 1.5),
    (Size(1194, 834), 2.0),
    (Size(1194, 834), 3.1),
  ]) {
    testWidgets('the first hint clears the open speed at $screen, $scale', (
      tester,
    ) async {
      await PhoneTour.run(
        tester,
        screen: screen,
        textScale: scale,
        browser: true,
        (tour) async {
          await tour.visit(['reader', 'test']);
          await tour.steps(['Reading mode', 'Focus']);
          final hint = find.descendant(
            of: find.byType(FirstTime),
            matching: find.byType(RichText),
          );
          final before = tester.getRect(hint);
          await tester.tap(find.byType(FocusPaceCapsule));
          await tour.settle(3);
          final ruler = tester.getRect(find.byType(PaceRuler));
          expect(tester.getRect(hint), before);
          expect(before.overlaps(ruler.inflate(12)), isFalse);
        },
      );
    });
  }
}
