import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

typedef Scene = void Function(Canvas canvas, Size size);

Paint fill(Color color) => Paint()..color = color;

Paint stroke(Color color, double width) => Paint()
  ..color = color
  ..style = PaintingStyle.stroke
  ..strokeWidth = width
  ..strokeCap = StrokeCap.round
  ..strokeJoin = StrokeJoin.round;

void wash(Canvas c, Size s, List<Color> colors, [List<double>? stops]) =>
    c.drawRect(
      Offset.zero & s,
      Paint()
        ..shader = LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: colors,
          stops: stops,
        ).createShader(Offset.zero & s),
    );

void glow(Canvas c, Offset at, double reach, Color color) => c.drawCircle(
  at,
  reach,
  Paint()
    ..shader = RadialGradient(
      colors: [color, color.withValues(alpha: 0)],
    ).createShader(Rect.fromCircle(center: at, radius: reach)),
);

void grain(Canvas c, Size s, int seed, {double strength = .07}) {
  final chance = math.Random(seed);
  for (final color in [Colors.white, Colors.black]) {
    c.drawPoints(ui.PointMode.points, [
      for (var i = 0; i < 9000; i++)
        Offset(chance.nextDouble() * s.width, chance.nextDouble() * s.height),
    ], stroke(color.withValues(alpha: strength), 1.5));
  }
}

Path ridge(Size s, double base, double rise, int seed, {int steps = 9}) {
  final chance = math.Random(seed);
  final path = Path()..moveTo(-10, s.height + 10);
  for (var i = 0; i <= steps; i++) {
    path.lineTo(
      s.width * (i / steps) + (chance.nextDouble() - .5) * 18,
      base - chance.nextDouble() * rise,
    );
  }
  return path
    ..lineTo(s.width + 10, s.height + 10)
    ..close();
}

void winterCrossing(Canvas c, Size s) {
  wash(
    c,
    s,
    const [
      Color(0xff0a1430),
      Color(0xff1c3564),
      Color(0xff5b7096),
      Color(0xffd9a27c),
    ],
    const [0, .34, .5, .6],
  );
  c
    ..drawPath(ridge(s, 366, 54, 4), fill(const Color(0xff33486f)))
    ..drawPath(ridge(s, 374, 26, 8), fill(const Color(0xff1f3157)));
  final sea = Rect.fromLTRB(0, 366, s.width, s.height);
  c.drawRect(
    sea,
    Paint()
      ..shader = const LinearGradient(
        begin: Alignment.topCenter,
        end: Alignment.bottomCenter,
        colors: [Color(0xff2b4470), Color(0xff0b1836), Color(0xff050b1c)],
      ).createShader(sea),
  );
  final chance = math.Random(3);
  for (var i = 0; i < 70; i++) {
    final down = chance.nextDouble();
    final y = 392 + down * 190;
    final reach = 26 + down * 74;
    final x = 206 + (chance.nextDouble() - .5) * reach * 1.7;
    c.drawLine(
      Offset(x, y),
      Offset(x + 6 + down * 26, y),
      stroke(
        const Color(0xffffc66e).withValues(alpha: .75 - down * .55),
        1.6 + down * 2.2,
      ),
    );
  }
  _ferry(c);
  _ice(c, s);
  for (var i = 0; i < 170; i++) {
    final near = chance.nextDouble();
    final at = Offset(
      chance.nextDouble() * s.width,
      chance.nextDouble() * s.height,
    );
    if (at.dy < 254 && at.dx > 40 && at.dx < 380) continue;
    c.drawCircle(
      at,
      .7 + near * near * 3.1,
      fill(Colors.white.withValues(alpha: .28 + near * .5)),
    );
  }
  grain(c, s, 1);
}

void _ferry(Canvas c) {
  glow(c, const Offset(212, 352), 150, const Color(0x66ffc06a));
  final smoke = stroke(const Color(0x55c9cfdf), 15);
  c.drawPath(
    Path()
      ..moveTo(252, 288)
      ..cubicTo(268, 250, 318, 262, 342, 226)
      ..cubicTo(352, 208, 384, 210, 430, 188),
    smoke,
  );
  const dark = Color(0xff0a1226);
  c
    ..drawPath(
      Path()
        ..moveTo(92, 362)
        ..lineTo(338, 362)
        ..lineTo(318, 402)
        ..lineTo(118, 402)
        ..close(),
      fill(dark),
    )
    ..drawRect(const Rect.fromLTRB(128, 336, 306, 364), fill(dark))
    ..drawRect(const Rect.fromLTRB(150, 312, 280, 338), fill(dark))
    ..drawRect(const Rect.fromLTRB(164, 296, 204, 314), fill(dark))
    ..drawRect(
      const Rect.fromLTRB(238, 286, 260, 314),
      fill(const Color(0xffa63c2c)),
    )
    ..drawRect(const Rect.fromLTRB(238, 286, 260, 292), fill(dark))
    ..drawLine(
      const Offset(108, 378),
      const Offset(326, 378),
      stroke(const Color(0xffe8dcc6), 2.4),
    )
    ..drawLine(
      const Offset(140, 312),
      const Offset(140, 262),
      stroke(dark, 2.6),
    );
  for (var i = 0; i < 9; i++) {
    c.drawRect(
      Rect.fromLTWH(138.0 + i * 18, 344, 10, 11),
      fill(const Color(0xffffd486)),
    );
  }
  for (var i = 0; i < 6; i++) {
    c.drawRect(
      Rect.fromLTWH(160.0 + i * 19, 319, 11, 10),
      fill(const Color(0xffffe0a4)),
    );
  }
  c.drawRect(
    const Rect.fromLTRB(168, 301, 200, 308),
    fill(const Color(0xffffc66e)),
  );
}

void _ice(Canvas c, Size s) {
  final chance = math.Random(12);
  for (var i = 0; i < 15; i++) {
    final y = 452 + i * 12.0 + chance.nextDouble() * 6;
    final near = (y - 440) / 190;
    final left = i.isEven;
    final x = left
        ? chance.nextDouble() * 110 - 34
        : s.width - chance.nextDouble() * 120 - 60;
    final wide = 44 + near * 96, high = 5 + near * 15;
    final floe = Path()
      ..moveTo(x, y)
      ..lineTo(x + wide * .28, y - high)
      ..lineTo(x + wide * .8, y - high * .8)
      ..lineTo(x + wide, y + high * .2)
      ..lineTo(x + wide * .6, y + high)
      ..lineTo(x + wide * .12, y + high * .8)
      ..close();
    c
      ..drawPath(
        floe.shift(Offset(0, high * .55)),
        fill(const Color(0xff4d6b98)),
      )
      ..drawPath(
        floe,
        fill(
          Color.lerp(const Color(0xffa9bad4), const Color(0xffe9eff7), near)!,
        ),
      );
  }
}

void meadow(Canvas c, Size s) {
  wash(c, s, const [Color(0xfff3e9d2), Color(0xffecdcba)]);
  final chance = math.Random(21);
  const petals = [Color(0xffc8452f), Color(0xffe0912c), Color(0xff3f5f8c)];
  for (var i = 0; i < 13; i++) {
    final x = 24 + i * 31.0 + chance.nextDouble() * 12;
    final top = 300 + chance.nextDouble() * 170;
    final sway = (chance.nextDouble() - .5) * 60;
    final head = Offset(x + sway, top);
    c.drawPath(
      Path()
        ..moveTo(x, s.height + 4)
        ..quadraticBezierTo(x - sway * .4, top + 130, head.dx, head.dy),
      stroke(const Color(0xff3d5a3a), 3),
    );
    for (final (side, down) in [(1, 90.0), (-1, 140.0)]) {
      final at = Offset(x + sway * .35, top + down);
      c.drawPath(
        Path()
          ..moveTo(at.dx, at.dy)
          ..quadraticBezierTo(
            at.dx + side * 26,
            at.dy - 34,
            at.dx + side * 34,
            at.dy - 52,
          )
          ..quadraticBezierTo(at.dx + side * 6, at.dy - 34, at.dx, at.dy),
        fill(const Color(0xff55764a)),
      );
    }
    final color = petals[i % 3];
    for (var p = 0; p < 7; p++) {
      final turn = p * math.pi * 2 / 7 + i;
      c.drawOval(
        Rect.fromCenter(
          center: head + Offset.fromDirection(turn, 13),
          width: 17,
          height: 17,
        ),
        fill(Color.lerp(color, Colors.white, p.isEven ? .1 : 0)!),
      );
    }
    c.drawCircle(head, 7, fill(const Color(0xff3a2a1c)));
  }
  grain(c, s, 5, strength: .05);
}

void tower(Canvas c, Size s) {
  wash(c, s, const [Color(0xff0e2a26), Color(0xff1d4a40), Color(0xff6f8f63)]);
  glow(c, const Offset(286, 330), 190, const Color(0x66f1e3a4));
  c
    ..drawCircle(const Offset(286, 330), 62, fill(const Color(0xfff3e7b3)))
    ..drawPath(ridge(s, 520, 40, 2, steps: 6), fill(const Color(0xff173a32)));
  final stone = Path()
    ..moveTo(112, 560)
    ..lineTo(126, 302)
    ..lineTo(118, 302)
    ..lineTo(118, 272);
  for (var i = 0; i < 4; i++) {
    stone
      ..lineTo(118 + i * 26.0, 272)
      ..lineTo(118 + i * 26.0 + 14, 272)
      ..lineTo(118 + i * 26.0 + 14, 286)
      ..lineTo(118 + i * 26.0 + 26, 286);
  }
  stone
    ..lineTo(222, 302)
    ..lineTo(214, 302)
    ..lineTo(228, 560)
    ..close();
  c.drawPath(stone, fill(const Color(0xff081a18)));
  for (final y in [352.0, 424.0]) {
    c.drawRRect(
      RRect.fromRectAndCorners(
        Rect.fromLTWH(162, y, 15, 30),
        topLeft: const Radius.circular(8),
        topRight: const Radius.circular(8),
      ),
      fill(const Color(0xffe9c66a)),
    );
  }
  c.drawPath(ridge(s, 566, 26, 9, steps: 7), fill(const Color(0xff081a18)));
  for (var i = 0; i < 9; i++) {
    final at = Offset(232 + i * 18.0, 262 - (i - 4).abs() * 13.0 + i * 4);
    c.drawPath(
      Path()
        ..moveTo(at.dx - 11, at.dy - 6)
        ..quadraticBezierTo(at.dx - 4, at.dy - 8, at.dx, at.dy)
        ..quadraticBezierTo(at.dx + 4, at.dy - 8, at.dx + 11, at.dy - 6),
      stroke(const Color(0xfff3e7b3), 2.4),
    );
  }
  grain(c, s, 6);
}

void peacock(Canvas c, Size s) {
  wash(c, s, const [Color(0xff121a45), Color(0xff0c1130)]);
  const root = Offset(210, 690);
  for (final (ring, reach) in [(0, 400.0), (1, 310.0), (2, 222.0)]) {
    final count = 13 - ring * 2;
    for (var i = 0; i < count; i++) {
      final turn = -math.pi * (.06 + .88 * i / (count - 1));
      final tip = root + Offset.fromDirection(turn, reach);
      c
        ..drawLine(root, tip, stroke(const Color(0xff9c7a35), 1.6))
        ..save()
        ..translate(tip.dx, tip.dy)
        ..rotate(turn + math.pi / 2);
      for (final (w, h, color) in const [
        (52.0, 84.0, Color(0xffc99a3f)),
        (44.0, 74.0, Color(0xff1f6a63)),
        (28.0, 40.0, Color(0xffe2b659)),
        (17.0, 23.0, Color(0xff131c4e)),
      ]) {
        c.drawOval(
          Rect.fromCenter(
            center: Offset(0, (84 - h) * -.1),
            width: w,
            height: h,
          ),
          fill(color),
        );
      }
      c.restore();
    }
  }
  grain(c, s, 7, strength: .05);
}
