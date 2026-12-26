import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/device_style.dart';
import 'package:wordperch_playground/reader/wide/tabs.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final width in const [600.0, 640.0, 700.0, 834.0]) {
    for (final language in const ['en', 'es']) {
      for (final textScale in const [1.0, 1.35]) {
        testWidgets('the tabs fit at $width, $language, text $textScale', (
          tester,
        ) async {
          await PhoneTour.run(
            tester,
            screen: Size(width, 900),
            textScale: textScale,
            (tour) async {
              await tour.visit(['home']);
              StyleScope.of(
                tester.element(find.byType(WideTabs)),
              )!.change((settings) => settings.setLanguage(language));
              await tour.settle(20);
              expect(tester.takeException(), isNull);
              final tabs = tester.getRect(find.byType(WideTabs));
              expect(tabs.left, greaterThanOrEqualTo(16));
              expect(tabs.right, lessThanOrEqualTo(width - 16));
              expect(
                find.text(language == 'es' ? 'Biblioteca' : 'Library'),
                findsWidgets,
              );
            },
          );
        });
      }
    }
  }
}
