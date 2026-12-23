import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/widgets.dart';

class LeafPose {
  const LeafPose({
    this.open = 1,
    this.fan = 0,
    this.stir = 0,
    this.turning = 0,
    this.glow = .5,
    this.ink = 1,
  });

  static const shut = LeafPose(open: 0, glow: .12, ink: .5);

  final double open, fan, stir, turning, glow, ink;

  static LeafPose lerp(LeafPose a, LeafPose b, double t) => LeafPose(
    open: ui.lerpDouble(a.open, b.open, t)!,
    fan: ui.lerpDouble(a.fan, b.fan, t)!,
    stir: ui.lerpDouble(a.stir, b.stir, t)!,
    turning: ui.lerpDouble(a.turning, b.turning, t)!,
    glow: ui.lerpDouble(a.glow, b.glow, t)!,
    ink: ui.lerpDouble(a.ink, b.ink, t)!,
  );
}

class LeafColors {
  const LeafColors(this.start, this.end, this.light);
  final Color start, end;
  final bool light;

  static LeafColors lerp(LeafColors a, LeafColors b, double t) => LeafColors(
    Color.lerp(a.start, b.start, t)!,
    Color.lerp(a.end, b.end, t)!,
    b.light,
  );
}

class Leaves {
  const Leaves({
    required this.pose,
    required this.colors,
    required this.time,
    this.level = 0,
    this.count = 30,
    this.depth = 1,
  });

  final LeafPose pose;
  final LeafColors colors;
  final double time, level, depth;
  final int count;

  static double _mix(double a, double b, double t) => a + (b - a) * t;

  double _angle(double u) {
    final side = u < .5 ? 1 : -1;
    final deep = u < .5 ? u * 2 : (1 - u) * 2;
    final pile = math.pi / 2 + side * math.pi * _mix(.475, .27, deep);
    final fan = _mix(math.pi * .955, math.pi * .045, u);
    final rest = _mix(pile, fan, pose.fan);
    final shut = math.pi / 2 + side * (1 - deep) * .05;
    return _mix(shut, rest, pose.open);
  }

  List<Offset> _curve(Offset spine, double length, double angle, double bend) {
    final side = math.cos(angle);
    final root = _mix(math.pi / 2, angle, .24);
    Offset at(double radius, double a) =>
        Offset(math.cos(a) * radius, -math.sin(a) * radius);
    final waist = _mix(root, angle, .78) + bend * .55;
    final tip = angle + bend;
    final droop = Offset(0, length * .085 * side * side);
    return [
      spine,
      spine + at(length * .40, root),
      spine + at(length * .78, waist) - droop * .7,
      spine + at(length, tip) + droop,
    ];
  }

  void paint(Canvas canvas, Size size) {
    final length = math.min(size.width * .47, size.height * .80);
    if (length <= 4) return;
    final spine = Offset(size.width / 2, size.height * .84);
    final dark = !colors.light;
    final voice = level.clamp(0.0, 1.0);
    final full = Offset.zero & size;

    if (pose.glow > 0) {
      final radius = length * (1.05 + voice * .22);
      final heart = spine - Offset(0, length * .30);
      final mid = Color.lerp(colors.start, colors.end, .5)!;
      final power = pose.glow * (.62 + voice * .5) * (dark ? .55 : .30);
      canvas.drawRect(
        full.inflate(length * .4),
        Paint()
          ..shader = ui.Gradient.radial(
            heart,
            radius,
            [
              mid.withValues(alpha: power.clamp(0.0, 1.0)),
              mid.withValues(alpha: (power * .38).clamp(0.0, 1.0)),
              mid.withValues(alpha: 0),
            ],
            const [0, .42, 1],
          ),
      );
    }

    final back = Offset(0, -length * .20 * depth);
    final turners = pose.turning > .02 ? 3 : 0;
    final total = count + turners;
    for (var i = 0; i < total; i++) {
      final flying = i >= count;
      double u, angle, bend, strength;
      if (flying) {
        final p = (time * .42 + (i - count) / turners) % 1.0;
        final eased = Curves.easeInOutSine.transform(p);
        u = 1 - eased;
        angle = _mix(math.pi * .10, math.pi * .90, eased);
        bend = -math.sin(p * math.pi) * .42;
        strength = math.sin(p * math.pi) * pose.turning * 1.6;
      } else {
        u = count == 1 ? .5 : i / (count - 1);
        angle = _angle(u);
        final edge = (u - .5).abs() * 2;
        final breath = math.sin(time * 1.15 + u * 5.2) * .018;
        final ripple =
            math.sin(time * 5.4 - edge * 5.0 + (u < .5 ? 0 : .9)) *
            (.05 + .15 * edge);
        final lift = voice * pose.stir * (.10 + .30 * edge);
        final side = u < .5 ? -1.0 : 1.0;
        bend = side * lift + (breath + ripple * voice * pose.stir) * pose.open;
        strength = 1;
      }
      final near = _curve(spine, length, angle, bend);
      final far = [
        for (final p in _curve(spine, length * .84, angle, bend * 1.25))
          p + back,
      ];
      final tint = Color.lerp(colors.start, colors.end, u)!;
      final sheet = Path()
        ..moveTo(near[0].dx, near[0].dy)
        ..cubicTo(
          near[1].dx,
          near[1].dy,
          near[2].dx,
          near[2].dy,
          near[3].dx,
          near[3].dy,
        )
        ..lineTo(far[3].dx, far[3].dy)
        ..cubicTo(
          far[2].dx,
          far[2].dy,
          far[1].dx,
          far[1].dy,
          far[0].dx,
          far[0].dy,
        )
        ..close();
      final body = (dark ? .115 : .105) * pose.ink * strength;
      canvas.drawPath(
        sheet,
        Paint()
          ..blendMode = dark ? BlendMode.plus : BlendMode.srcOver
          ..shader = ui.Gradient.linear(spine + back * .5, near[3], [
            tint.withValues(alpha: (body * .25).clamp(0.0, 1.0)),
            tint.withValues(alpha: (body * (1 + voice * .7)).clamp(0.0, 1.0)),
          ]),
      );
      final edgePath = Path()
        ..moveTo(near[0].dx, near[0].dy)
        ..cubicTo(
          near[1].dx,
          near[1].dy,
          near[2].dx,
          near[2].dy,
          near[3].dx,
          near[3].dy,
        );
      final bright = dark
          ? Color.lerp(tint, const Color(0xffffffff), .45)!
          : tint;
      final line = (.62 * pose.ink * strength * (.75 + voice * .5)).clamp(
        0.0,
        1.0,
      );
      canvas.drawPath(
        edgePath,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeCap = StrokeCap.round
          ..strokeWidth = length < 60 ? 1 : (length / 170).clamp(.9, 1.4)
          ..shader = ui.Gradient.linear(
            spine,
            near[3],
            [
              bright.withValues(alpha: line * .10),
              bright.withValues(alpha: line * .55),
              bright.withValues(alpha: line),
            ],
            const [0, .55, 1],
          ),
      );
    }
  }
}
