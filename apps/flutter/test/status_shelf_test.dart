import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/wide/tabs.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (window, height) in const [(834.0, 1194.0), (1194.0, 834.0)]) {
    testWidgets('a shelf’s name stands beside the tabs at $window', (
      tester,
    ) async {
      await PhoneTour.run(tester, screen: Size(window, height), (tour) async {
        await tour.visit(['library']);
        await tour.settle(20);
        await tour.tapStarting('Unread');
        await tour.settle(20);
        final tabs = tester.getRect(find.byType(WideTabs).last);
        final name = tester.getRect(find.text('Not started').last);
        expect(name.right, lessThan(tabs.left));
        expect(name.center.dy, closeTo(tabs.center.dy, 1));
      });
    });
  }
}
