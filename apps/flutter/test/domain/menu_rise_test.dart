import 'dart:ui';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/menu_drop.dart';
import 'package:wordperch_playground/domain/menu_rise.dart';
import 'package:wordperch_playground/domain/menu_run.dart';

const _cover = Rect.fromLTWH(22, 326, 136, 206);
const _menu = Rect.fromLTWH(21.3, 549, 250, 187.7);

const _appleOpening = <(double, double, double)>[
  (70, .755, 586.7),
  (77, .79, 594.7),
  (83, .82, 602.3),
  (90, .845, 609),
  (97, .87, 614.7),
  (103, .895, 620),
  (110, .915, 625),
  (117, .935, 629),
  (124, .945, 632.3),
  (134, .965, 636.7),
  (150, .99, 642),
  (177, 1.01, 646),
  (197, 1.015, 647),
  (217, 1.015, 647.7),
  (257, 1.01, 646.7),
];

const _appleClosing = <(double, double, double)>[
  (3, .98, 639),
  (6, .955, 633.3),
  (9.5, .92, 627.3),
  (13, .9, 621),
  (16.3, .87, 614.7),
  (19.7, .845, 607.7),
  (23, .82, 601),
  (26, .785, 594.3),
  (29.5, .765, 587.3),
  (33, .73, 580.7),
  (36, .71, 573.3),
  (40, .68, 567),
];

DropPose _at(MenuRise way, double ms) =>
    way.pose(ms, button: _cover, menu: _menu, joined: true);

void main() {
  test(
    'the rows follow the held menu of iOS 27.2, filmed ten times slower',
    () {
      for (final (way, seen) in [
        (MenuRise.opens, _appleOpening),
        (MenuRise.closes, _appleClosing),
      ]) {
        for (final (ms, scale, middle) in seen) {
          final words = _at(way, ms).words;
          expect(words.scale, moreOrLessEquals(scale, epsilon: .015));
          expect(words.middle.dy, moreOrLessEquals(middle, epsilon: 3));
        }
      }
    },
  );

  test(
    'a held menu starts at the cover, ends in place and stays one piece',
    () {
      final first = _at(MenuRise.opens, 0), last = _at(MenuRise.opens, 340);
      expect(first.glass, 0);
      expect(_cover.overlaps(first.body.outerRect), isTrue);
      expect((first.body.center - _cover.center).distance, lessThan(40));
      expect(last.body.outerRect.center.dy, closeTo(_menu.center.dy, .01));
      expect(last.body.width, closeTo(_menu.width, .01));
      expect(last.body.tlRadiusX, MenuDrop.corner);
      expect((last.glass, last.frost, last.words.strength), (1, 1, 1));
      expect(_at(MenuRise.closes, 80).glass, 0);
      for (final way in [MenuRise.opens, MenuRise.closes]) {
        for (var ms = 0.0; ms <= way.time.inMilliseconds; ms += 2) {
          final now = _at(way, ms);
          expect(now.tip, isNull);
          expect((now.melt, now.words.bend, now.icon.strength), (0, 0, 0));
          if (now.words.strength < .15) continue;
          final rows = now.words.scale * _menu.width;
          expect(rows, lessThan(now.body.width * 1.13));
        }
      }
    },
  );

  test('closing while it still opens carries on from the same place', () {
    const place = (button: _cover, menu: _menu, joined: false);
    const opens = DropRun(MenuRise.opens), closes = DropRun(MenuRise.closes);
    for (final ms in [30.0, 60.0, 110.0, 170.0]) {
      final before = opens.pose(ms, place);
      final after = opens.turned(closes, ms, place).pose(0, place);
      expect(after.glass, moreOrLessEquals(before.glass, epsilon: .001));
      expect(
        after.body.center,
        offsetMoreOrLessEquals(before.body.center, epsilon: .01),
      );
      expect(after.body.width, moreOrLessEquals(before.body.width));
      expect(after.words.scale, moreOrLessEquals(before.words.scale));
    }
  });
}
