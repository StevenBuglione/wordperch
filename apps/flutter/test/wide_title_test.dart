import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/wide/tabs.dart';
import 'package:wordperch_playground/ui/typography.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (window, scale, beside) in const [
    (Size(620, 900), 1.0, false),
    (Size(834, 1194), 1.0, true),
    (Size(834, 1194), 1.9, false),
    (Size(1194, 834), 1.0, true),
    (Size(1194, 834), 53 / 17, false),
  ]) {
    testWidgets('titles stay clear of the tabs at $window and $scale', (
      tester,
    ) async {
      await PhoneTour.run(tester, screen: window, textScale: scale, (
        tour,
      ) async {
        for (final page in const ['library', 'notebook']) {
          await tour.visit([page]);
          final tabs = tester.getRect(find.byType(WideTabs));
          final titles = find.byType(PhoneTitle).hitTestable();
          expect(titles, findsWidgets, reason: page);
          expect(
            tester.getRect(titles.first).overlaps(tabs),
            isFalse,
            reason: page,
          );
          expect(
            tester.getRect(titles.first).top < tabs.bottom,
            beside && !(page == 'notebook' && window.width < 1000),
            reason: page,
          );
          expect(tester.takeException(), isNull);
        }
      });
    });
  }
}
