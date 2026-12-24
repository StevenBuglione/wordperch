import 'dart:math' as math;
import 'dart:ui';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/menu_drop.dart';

const button = Rect.fromLTWH(342, 62, 44, 44);
const menu = Rect.fromLTWH(136, 62, 250, 188);

const recordedOpening = {
  50: (332.7, 124.2, 74.0, 69.0),
  83: (306.8, 164.6, 139.7, 134.6),
  117: (286.2, 177.3, 189.4, 156.1),
  150: (271.7, 180.0, 222.5, 176.0),
  200: (260.8, 170.2, 250.5, 188.3),
  250: (258.2, 161.0, 257.4, 192.1),
};
const recordedClosing = {
  33: (269.9, 183.0, 230.2, 178.1),
  67: (286.6, 184.6, 192.6, 157.0),
  100: (304.8, 165.8, 149.6, 129.5),
  133: (321.8, 141.0, 110.9, 99.7),
  167: (336.0, 119.8, 78.6, 72.6),
  200: (346.2, 106.6, 53.7, 48.9),
};

DropPose pose(
  MenuDrop way,
  int milliseconds, {
  Rect from = button,
  Rect to = menu,
  bool joined = true,
}) {
  final share = milliseconds / way.time.inMilliseconds;
  return way.at(
    way.towardMenu ? share : 1 - share,
    button: from,
    menu: to,
    joined: joined,
  );
}

double gap(DropPose pose) {
  final tip = pose.tip!, body = pose.body;
  final one = tip.outerRect.deflate(tip.tlRadiusX);
  final other = body.outerRect.deflate(body.tlRadiusX);
  final apart = Offset(
    math.max(0, math.max(one.left - other.right, other.left - one.right)),
    math.max(0, math.max(one.top - other.bottom, other.top - one.bottom)),
  );
  return apart.distance - tip.tlRadiusX - body.tlRadiusX;
}

void main() {
  test('the drop follows the frames recorded from iOS 27.2', () {
    for (final (way, frames) in [
      (MenuDrop.opens, recordedOpening),
      (MenuDrop.closes, recordedClosing),
    ]) {
      for (final MapEntry(key: at, value: (x, y, wide, high))
          in frames.entries) {
        final body = pose(way, at).body.outerRect;
        expect(body.center.dx, closeTo(x, 2), reason: '$at ms across');
        expect(body.center.dy, closeTo(y, 2), reason: '$at ms down');
        expect(body.width, closeTo(wide, 3), reason: '$at ms wide');
        expect(body.height, closeTo(high, 3), reason: '$at ms high');
      }
    }
  });

  test('it starts as the button and ends as the menu', () {
    for (final to in [menu, const Rect.fromLTWH(100, 62, 286, 430)]) {
      final first = pose(MenuDrop.opens, 0, to: to);
      expect(first.body.outerRect.center, button.center);
      expect(first.body.width, closeTo(button.width, .01));
      for (final rest in [
        pose(MenuDrop.opens, 480, to: to),
        pose(MenuDrop.closes, 0, to: to),
      ]) {
        expect(rest.body.left, closeTo(to.left, .01));
        expect(rest.body.bottom, closeTo(to.bottom, .01));
        expect(rest.body.tlRadiusX, MenuDrop.corner);
        expect(rest.tip, isNull);
        expect((rest.words.scale, rest.words.strength), (1, 1));
        expect((rest.words.blur, rest.words.bend, rest.frost), (0, 0, 1));
      }
      final last = pose(MenuDrop.closes, 500, to: to);
      expect(last.body.isEmpty, isTrue);
      expect(last.tip!.outerRect, button);
      expect(last.icon.strength, 1);
    }
  });

  test('a tall menu also swells as a round drop', () {
    const tall = Rect.fromLTWH(100, 62, 286, 430);
    for (final at in [50, 67, 83]) {
      final body = pose(MenuDrop.opens, at, to: tall).body;
      expect(body.width / body.height, inInclusiveRange(.9, 1.1));
      expect(body.tlRadiusX, closeTo(body.outerRect.shortestSide / 2, .01));
    }
  });

  test('the drop never tears from its button on the way back', () {
    for (final (from, to) in [
      (button, menu),
      (button, const Rect.fromLTWH(100, 62, 286, 430)),
      (const Rect.fromLTWH(274, 62, 112, 44), menu),
      (
        const Rect.fromLTWH(20, 760, 44, 44),
        const Rect.fromLTWH(20, 500, 286, 304),
      ),
    ]) {
      for (var at = 67; at < 283; at++) {
        final now = pose(MenuDrop.closes, at, from: from, to: to);
        if (now.body.isEmpty) continue;
        expect(gap(now), lessThan(now.melt / 2 + 1), reason: '$at ms, $to');
      }
    }
  });

  test('nothing jumps between two frames', () {
    for (final way in [MenuDrop.opens, MenuDrop.closes]) {
      var before = pose(way, 0);
      for (var at = 1; at <= way.time.inMilliseconds; at++) {
        final now = pose(way, at);
        final moved = now.body.outerRect.center - before.body.outerRect.center;
        expect(moved.distance, lessThan(3), reason: '$at ms');
        expect((now.body.width - before.body.width).abs(), lessThan(3));
        expect(
          (now.words.strength - before.words.strength).abs(),
          lessThan(.1),
        );
        before = now;
      }
    }
  });

  test('a menu with no glass button of its own has no tip', () {
    expect(pose(MenuDrop.closes, 200, joined: false).tip, isNull);
  });

  test(
    'words are written from a frame before they show until they are gone',
    () {
      bool opening(double ms) => MenuDrop.opens.writes(ms / 480);
      bool closing(double ms) => MenuDrop.closes.writes(1 - ms / 500);
      expect([0.0, 17.0, 33.0].map(opening), everyElement(isFalse));
      expect([34.0, 50.0, 200.0, 480.0].map(opening), everyElement(isTrue));
      expect([0.0, 50.0, 99.0].map(closing), everyElement(isTrue));
      expect([101.0, 300.0, 500.0].map(closing), everyElement(isFalse));
    },
  );
}
