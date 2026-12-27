import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/carried_place.dart';

import 'support/phone_tour.dart';

const _said = 'Your place was in another edition';

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (name, screen, tv) in [
    ('phone', const Size(402, 874), false),
    ('wide window', const Size(1440, 900), false),
    ('TV', const Size(1920, 1080), true),
  ]) {
    testWidgets('the $name says the place was in another edition', (
      tester,
    ) async {
      for (final (state, times) in [('edition', 1), ('owner', 0)]) {
        await PhoneTour.run(tester, state: state, screen: screen, tv: tv, (
          tour,
        ) async {
          await tour.visit(['reader', 'test']);
          await tour.settle();
          expect(
            find.textContaining(_said),
            findsNWidgets(times),
            reason: state,
          );
          expect(find.byType(CarriedPlace), findsNWidgets(tv ? 0 : times));
        });
      }
    });
  }

  testWidgets('the phone’s words about another edition can be closed', (
    tester,
  ) async {
    await PhoneTour.run(
      tester,
      state: 'edition',
      screen: const Size(402, 874),
      (tour) async {
        await tour.visit(['reader', 'test']);
        await tour.settle();
        expect(find.byType(CarriedPlace), findsOneWidget);
        await tour.tap('Close');
        expect(find.byType(CarriedPlace), findsNothing);
      },
    );
  });
}
