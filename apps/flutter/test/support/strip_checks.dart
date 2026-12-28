import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'phone_pages.dart';
import 'phone_tour.dart';
import 'strip_clear.dart';

void checkStrip(Size screen, [Size? then]) {
  setUpAll(PhoneTour.loadFonts);
  for (final page in phonePages) {
    testWidgets('${page.name} stays clear of Android’s buttons', (
      tester,
    ) async {
      await PhoneTour.run(
        tester,
        screen: screen,
        edges: StripClear.edges(screen),
        state: page.state,
        signedOut: page.signedOut,
        welcomed: page.welcomed,
        path: page.path,
        layout: page.layout,
        replies: page.replies,
        music: page.sampleMusic,
        (tour) async {
          await page.open(tour);
          final strip = StripClear(tour, StripClear.stripOf(screen));
          expect(
            [
              ...await strip.check(),
              if (then != null) ...await StripClear.after(tour, then),
            ],
            isEmpty,
            reason: page.name,
          );
        },
      );
    });
  }
}
