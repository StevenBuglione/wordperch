import 'dart:ui';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/menu_drop.dart';
import 'package:wordperch_playground/domain/menu_run.dart';

const place = (
  button: Rect.fromLTWH(206, 0, 44, 44),
  menu: Rect.fromLTWH(0, 0, 250, 188),
  joined: true,
);

List<double> body(DropRun run, double ms) {
  final at = run.pose(ms, place).body;
  return [
    at.center.dx,
    at.center.dy,
    at.width,
    at.height,
    at.tlRadiusX,
    run.pose(ms, place).words.strength * 100,
  ];
}

void main() {
  const open = DropRun(MenuDrop.opens), close = DropRun(MenuDrop.closes);
  const back = DropRun(MenuDrop.opens, back: true);
  final turns = [
    for (var ms = 20.0; ms <= 460; ms += 20) ...[
      ('opening, turned back at $ms', open, close, ms),
      ('closing, opened again at $ms', close, open, ms),
      ('opening, plain, turned back at $ms', open, back, ms),
      ('closing, plain, opened again at $ms', back, open, ms),
    ],
  ];

  test('a caught menu keeps its place and its speed', () {
    for (final (name, before, next, ms) in turns) {
      final after = before.turned(next, ms, place);
      final here = body(before, ms), there = body(after, 0);
      final was = body(before, ms - 2), then = body(after, 2);
      for (var i = 0; i < here.length; i++) {
        expect(there[i], closeTo(here[i], .6), reason: '$name, number $i');
        expect(
          then[i] - there[i],
          closeTo(here[i] - was[i], 3.2),
          reason: '$name, the speed of number $i',
        );
      }
    }
  });

  test('it moves little faster than the menu does by itself', () {
    double fastest(DropRun run) {
      var most = 0.0;
      for (var ms = 1.0; ms <= run.lasts; ms++) {
        final now = body(run, ms), was = body(run, ms - 1);
        for (var i = 0; i < 4; i++) {
          most = [
            most,
            (now[i] - was[i]).abs(),
          ].reduce((a, b) => a > b ? a : b);
        }
      }
      return most;
    }

    final usual = [open, close].map(fastest).reduce((a, b) => a > b ? a : b);
    for (final (name, before, next, ms) in turns) {
      expect(
        fastest(before.turned(next, ms, place)),
        lessThan(usual * (next.back ? 1.35 : 1.2)),
        reason: name,
      );
    }
  });

  test('it ends exactly where it would have without the catch', () {
    for (final (name, before, next, ms) in turns) {
      final after = before.turned(next, ms, place);
      final rest = body(after, after.lasts);
      final usual = body(next, next.lasts);
      for (var i = 0; i < rest.length; i++) {
        expect(rest[i], closeTo(usual[i], .01), reason: '$name, number $i');
      }
    }
  });

  test('it can be caught again and again', () {
    var run = open;
    var next = close;
    for (var turn = 0; turn < 12; turn++) {
      final after = run.turned(next, 45, place);
      final here = body(run, 45), there = body(after, 0);
      for (var i = 0; i < here.length; i++) {
        expect(there[i], closeTo(here[i], .6), reason: 'turn $turn, number $i');
      }
      for (var ms = 0.0; ms < 45; ms += 5) {
        for (final n in body(after, ms)) {
          expect(n.isFinite && n.abs() < 500, isTrue);
        }
      }
      run = after;
      next = next == close ? open : close;
    }
  });
}
