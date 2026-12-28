import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/reader_sheet.dart';

import 'support/phone_pages.dart';
import 'support/phone_tour.dart';

const _lying = Size(1194, 834), _upright = Size(834, 1194);

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('a card stays open when the iPad is turned', (tester) async {
    final page = phonePages.firstWhere((page) => page.name == 'Backup storage');
    await PhoneTour.run(
      tester,
      screen: _lying,
      state: page.state,
      replies: page.replies,
      (tour) async {
        await page.open(tour);
        final card = find.byType(SheetGrip).hitTestable();
        final open = card.evaluate().length;
        for (final window in [_upright, _lying]) {
          tester.view.physicalSize = window;
          await tour.settle();
          expect(tester.takeException(), isNull, reason: 'at $window');
          expect(card.evaluate(), hasLength(open));
        }
      },
    );
  });
}
