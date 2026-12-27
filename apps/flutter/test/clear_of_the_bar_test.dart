import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'support/bar_clear.dart';
import 'support/phone_pages.dart';
import 'support/phone_tour.dart';

const _lying = Size(1194, 834), _upright = Size(834, 1194);
const _desk = Size(1440, 900), _narrow = Size(1024, 700);

const _surelyBarred = {
  'Export notes',
  'Notebook',
  'A full Library',
  'Models and privacy',
  'Watch history',
};

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('something under the bar is told', (tester) async {
    await PhoneTour.run(tester, screen: _lying, (tour) async {
      await tour.visit(['notebook']);
      final clear = BarClear(tour);
      final bar = clear.bar!;
      final entry = OverlayEntry(
        builder: (_) => Positioned.fromRect(
          rect: bar.deflate(12),
          child: IgnorePointer(
            ignoring: false,
            child: GestureDetector(
              onTap: () {},
              child: const Text('Hidden', textDirection: TextDirection.ltr),
            ),
          ),
        ),
      );
      Overlay.of(tour.context).insert(entry);
      await tour.settle(2);
      expect(clear.beneath(bar).map((found) => found.name), contains('Hidden'));
      entry.remove();
      await tour.settle(2);
      entry.dispose();
    });
  });

  for (final page in phonePages) {
    testWidgets('${page.name} ends above the mini player', (tester) async {
      var barred = false;
      Future<void> look(Size screen) => PhoneTour.run(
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
            reason: 'the main button of ${page.name} at $screen',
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
            reason: '${page.name} at $screen, bar $bar',
          );
        },
      );

      await look(_lying);
      if (_surelyBarred.contains(page.name)) expect(barred, isTrue);
      if (!barred) return;
      for (final screen in [_desk, _narrow, _upright]) {
        await look(screen);
      }
    });
  }
}
