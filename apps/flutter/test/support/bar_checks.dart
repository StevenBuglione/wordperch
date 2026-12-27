import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

import 'bar_clear.dart';
import 'phone_pages.dart';
import 'phone_tour.dart';

const _surelyBarred = {
  'Export notes',
  'Notebook',
  'A full Library',
  'Models and privacy',
  'Watch history',
};

void checkBar(Size screen) {
  setUpAll(PhoneTour.loadFonts);

  for (final page in phonePages) {
    testWidgets('${page.name} ends above the mini player', (tester) async {
      var barred = false;
      await PhoneTour.run(
        tester,
        screen: screen,
        state: page.state,
        signedOut: page.signedOut,
        welcomed: page.welcomed,
        path: page.path,
        layout: page.layout,
        replies: page.replies,
        music: page.sampleMusic,
        (tour) async {
          await page.open(tour);
          final clear = BarClear(tour);
          final resting = clear.bar;
          if (resting == null) return;
          barred = true;
          expect(
            [
              for (final found in clear.beneath(resting))
                if (found.main) '${found.name} ${found.place}',
            ],
            isEmpty,
            reason: 'the main button of ${page.name} at rest',
          );
          await clear.toTheEnd();
          final bar = clear.bar;
          if (bar == null) return;
          expect(
            [
              for (final found in clear.beneath(bar))
                '${found.name} ${found.place}',
            ],
            isEmpty,
            reason: '${page.name}, bar $bar',
          );
        },
      );
      if (_surelyBarred.contains(page.name)) expect(barred, isTrue);
    });
  }
}
