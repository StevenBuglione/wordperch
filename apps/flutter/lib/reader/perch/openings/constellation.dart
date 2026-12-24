import 'dart:math' as math;
import 'dart:ui';

import '../opening.dart';
import '../pace.dart';
import '../shapes.dart';
import '../stage.dart';

class Constellation extends Opening {
  const Constellation();
  @override
  String get id => 'stars';
  @override
  Entry get entry => const Entry(birdFades: (2, 2.5), flash: 2.35);
  @override
  double glow(double t) => mix(.35, 1, seg(t, 1.8, 2.6));
  @override
  double rays(double t) => mix(.3, 1, smooth(seg(t, 2.4, openingEnd)));

  static double _scatter(int i, double by) {
    final v = math.sin((i + 1) * by) * 43758.5;
    return v - v.floorToDouble();
  }

  static final _sky = [
    for (var i = 0; i < 74; i++)
      (
        at: Offset(
          _scatter(i, 12.98) * frameWidth,
          _scatter(i, 78.23) * 430 - 20,
        ),
        radius: .5 + _scatter(i, 39.4) * 1.1,
        phase: _scatter(i, 4.1) * 7,
        born: .1 + _scatter(i, 9.7) * .8,
      ),
  ];

  static Offset _corner(int i, double t) {
    final perch = onStage(birdCorners[i % birdCorners.length]);
    final apart = 1 - out(seg(t, .2 + i * .02, 1 + i * .03));
    return perch +
        Offset(math.sin(i * 7.3) * 46 * apart, math.cos(i * 4.7) * 38 * apart);
  }

  @override
  void beforeBird(Stage stage, double t) {
    final canvas = stage.canvas, glyphs = stage.glyphs;
    final color = stage.palette.star;
    final night = 1 - smooth(seg(t, 2.5, 3.2));
    for (final star in _sky) {
      glyphs.star(
        star.at.dx,
        star.at.dy - 6 * t,
        star.radius,
        seg(t, star.born, star.born + .3) *
            (.45 + .4 * math.sin(t * 3 + star.phase)) *
            night,
      );
    }
    final falling = seg(t, .55, 1.05);
    if (falling > 0 && falling < 1) {
      final at = Offset(mix(330, 70, falling), mix(40, 170, falling));
      final tail = at + const Offset(90, -45);
      final shown = math.sin(math.pi * falling);
      canvas.drawLine(
        at,
        tail,
        Paint()
          ..strokeWidth = 1.6
          ..shader = Gradient.linear(at, tail, [
            color.withValues(alpha: shown),
            color.withValues(alpha: 0),
          ]),
      );
      glyphs.star(at.dx, at.dy, 1.6, shown);
    }
    final fade = 1 - smooth(seg(t, 2.1, 2.5));
    final count = birdCorners.length, drawn = seg(t, .85, 2) * count;
    if (fade > 0 && drawn > 0) {
      final lines = Path();
      for (var i = 0; i < count && i < drawn; i++) {
        final from = _corner(i, t);
        final to = Offset.lerp(from, _corner(i + 1, t), within(drawn - i))!;
        lines
          ..moveTo(from.dx, from.dy)
          ..lineTo(to.dx, to.dy);
      }
      canvas.drawPath(
        lines,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 1.1
          ..color = color.withValues(alpha: .62 * fade),
      );
    }
    for (var i = 0; i < count; i++) {
      final near = math.exp(-math.pow((drawn - i) * 1.1, 2));
      final at = _corner(i, t);
      glyphs.star(
        at.dx,
        at.dy,
        1.5 + near * 1.6,
        seg(t, .2 + i * .02, .5 + i * .02) *
            (.85 + .15 * math.sin(t * 5 + i)) *
            fade,
      );
    }
    final eye = onStage(const Offset(661, 320));
    glyphs
      ..star(eye.dx, eye.dy, 1.7, seg(t, 1.7, 1.9) * fade)
      ..flush(canvas);
  }
}
