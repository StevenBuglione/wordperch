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

void checkBar(Size screen, [List<Size> then = const []]) {
  setUpAll(PhoneTour.loadFonts);

  for (final page in phonePages) {
    testWidgets('${page.name} ends above the mini player', (tester) async {
      final barred = <Size>{};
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
          final found = <String>[];
          for (final size in [screen, ...then]) {
            if (size != screen) {
              BarClear(tour).toTheStart();
              await tour.becomes(size);
            }
            final clear = BarClear(tour);
            final resting = clear.bar;
            if (resting == null) continue;
            barred.add(size);
            found.addAll([
              for (final one in clear.beneath(resting))
                if (one.main) '$size at rest ${one.name} ${one.place}',
            ]);
            await clear.toTheEnd();
            final bar = clear.bar;
            if (bar == null) continue;
            found.addAll([
              for (final one in clear.beneath(bar))
                '$size ${one.name} ${one.place}, bar $bar',
            ]);
          }
          expect(found, isEmpty, reason: page.name);
        },
      );
      if (_surelyBarred.contains(page.name)) expect(barred, {screen, ...then});
    });
  }
}
