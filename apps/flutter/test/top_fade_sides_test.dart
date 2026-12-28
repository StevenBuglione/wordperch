import 'dart:math' as math;

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

import 'support/page_measure.dart';
import 'support/phone_tour.dart';

const _sideways = Size(874, 402);

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final appearance in ['DARK', 'PAPER']) {
    for (final (phone, edges) in [
      ('iPhone', const FakeViewPadding(left: 59, right: 59, bottom: 21)),
      (
        'Android with buttons',
        const FakeViewPadding(left: 62, top: 24, right: 48),
      ),
      (
        'Android with gestures',
        const FakeViewPadding(left: 40, top: 24, bottom: 24),
      ),
      (
        'Android turned the other way',
        const FakeViewPadding(left: 48, top: 24, right: 40),
      ),
    ]) {
      for (final page in ['Home', 'Library']) {
        testWidgets('$page fades from side to side on a sideways $phone, '
            '$appearance', (tester) async {
          await PhoneTour.run(
            tester,
            (tour) async {
              if (page == 'Library') await tour.tap(page);
              await tour.loadPictures();
              final position = PageMeasure(tester).position!;
              position.jumpTo(math.min(120, position.maxScrollExtent));
              await tour.settle(12);
              expect(await _boxed(tour, edges), isEmpty);
            },
            screen: _sideways,
            appearance: appearance,
            edges: edges,
          );
        });
      }
    }
  }
}

Future<List<String>> _boxed(PhoneTour tour, FakeViewPadding edges) async {
  final (:width, :height, :bytes) = await tour.pixels();
  int apart(int x, int y, int otherX, int otherY) {
    final a = (y * width + x) * 4, b = (otherY * width + otherX) * 4;
    return [
      for (var i = 0; i < 3; i++) (bytes[a + i] - bytes[b + i]).abs(),
    ].reduce(math.max);
  }

  double share(Iterable<int> steps) =>
      steps.where((step) => step >= 3).length / steps.length;
  final left = edges.left.round(), right = width - edges.right.round();
  final top = edges.top.round();
  return [
    for (final side in [left, right])
      if (side > 1 && side < width - 1)
        if (share([
              for (var y = top + 4; y < top + 40; y++)
                apart(side - 2, y, side + 1, y),
            ])
            case final cut when cut > .5)
          'the fade ends at the side, at $side',
    if (top > 0)
      if (share([
            for (var x = left; x < right; x++) apart(x, top - 2, x, top + 1),
          ])
          case final cut when cut > .1)
        'the fade starts below the clock, at $top',
  ];
}
