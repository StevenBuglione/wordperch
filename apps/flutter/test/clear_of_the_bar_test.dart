import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'support/bar_checks.dart';
import 'support/bar_clear.dart';
import 'support/phone_tour.dart';

const _lying = Size(1194, 834);
const _others = [Size(834, 1194), Size(1024, 700), Size(1440, 900)];

void main() {
  checkBar(_lying, _others);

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
}
