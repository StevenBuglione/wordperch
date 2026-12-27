import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/wide/beside.dart';

import 'support/phone_tour.dart';

const _screen = Size(1194, 834);

Future<int> _step(PhoneTour tour, double edge) async {
  final (:width, :height, :bytes) = await tour.pixels();
  expect((width, height), (_screen.width, _screen.height));
  var most = 0;
  for (var y = 140; y < 700; y += 7) {
    for (var channel = 0; channel < 3; channel++) {
      int at(int x) => bytes[(y * width + x) * 4 + channel];
      final apart = (at(edge.floor() - 3) - at(edge.ceil() + 2)).abs();
      if (apart > most) most = apart;
    }
  }
  return most;
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final look in ['DARK', 'PAPER']) {
    testWidgets('the light runs on behind a page beside the list, $look', (
      tester,
    ) async {
      await PhoneTour.run(
        tester,
        screen: _screen,
        appearance: look,
        edges: const FakeViewPadding(),
        (tour) async {
          final (:start, :width) = ListBeside.seat(_screen.width, 1);
          await tour.visit(['notebook']);
          await tour.tapStarting('All highlights and notes');
          await tour.tapStarting('New note');
          for (final edge in [start, start + width]) {
            expect(await _step(tour, edge), lessThan(5), reason: 'choosing');
          }
          await tester.tap(find.text('Orchard').hitTestable().first);
          await tour.settle();
          for (final edge in [start, start + width]) {
            expect(await _step(tour, edge), lessThan(5), reason: 'writing');
          }
        },
      );
    });
  }
}
