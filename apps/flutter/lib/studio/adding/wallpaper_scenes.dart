import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import 'scenes.dart';

const _mustard = Color(0xffd6a02c), _ochre = Color(0xffa36a14);

void _curl(Canvas c, Offset at, double size, double side, Paint line) {
  c.drawPath(
    Path()
      ..moveTo(at.dx, at.dy + size)
      ..cubicTo(
        at.dx + side * size * .9,
        at.dy + size * .7,
        at.dx + side * size * .95,
        at.dy - size * .5,
        at.dx,
        at.dy - size,
      )
      ..moveTo(at.dx + side * size * .62, at.dy + size * .2)
      ..cubicTo(
        at.dx + side * size * 1.02,
        at.dy - size * .1,
        at.dx + side * size * .7,
        at.dy - size * .72,
        at.dx + side * size * .4,
        at.dy - size * .3,
      )
      ..cubicTo(
        at.dx + side * size * .26,
        at.dy - size * .08,
        at.dx + side * size * .5,
        at.dy + size * .1,
        at.dx + side * size * .56,
        at.dy - size * .16,
      ),
    line,
  );
}

void paper(Canvas c, Size s, {double cell = 70, double deep = 1}) {
  final dark = stroke(_ochre.withValues(alpha: .85 * deep), cell * .055);
  final leaf = fill(const Color(0xff7d7a2a).withValues(alpha: .8 * deep));
  for (var row = -1; row * cell * 1.1 < s.height + cell; row++) {
    for (var col = 0; col * cell < s.width + cell; col++) {
      final at = Offset(
        col * cell + (row.isOdd ? cell / 2 : 0),
        row * cell * 1.1 + cell * .5,
      );
      _curl(c, at, cell * .52, 1, dark);
      _curl(c, at, cell * .52, -1, dark);
      for (final side in [1, -1]) {
        c
          ..save()
          ..translate(at.dx + side * cell * .17, at.dy + cell * .18)
          ..rotate(side * .7)
          ..drawOval(
            Rect.fromCenter(
              center: Offset.zero,
              width: cell * .13,
              height: cell * .36,
            ),
            leaf,
          )
          ..restore();
      }
      c
        ..drawCircle(
          at.translate(0, -cell * .2),
          cell * .115,
          fill(const Color(0xffb4441f).withValues(alpha: deep)),
        )
        ..drawCircle(
          at.translate(0, -cell * .2),
          cell * .05,
          fill(const Color(0xfff2cf6b).withValues(alpha: deep)),
        );
    }
  }
}

void tornPaper(Canvas c, Size s) {
  wash(c, s, const [_mustard, Color(0xffc78f22)]);
  paper(c, s);
  final chance = math.Random(5);
  final edge = <Offset>[
    for (var i = 0; i <= 16; i++)
      Offset(34 + i * 22.0, 96 + chance.nextDouble() * 26),
    for (var i = 0; i <= 13; i++)
      Offset(374 + chance.nextDouble() * 26, 118 + i * 21.0),
    for (var i = 0; i <= 16; i++)
      Offset(372 - i * 21.0, 388 + chance.nextDouble() * 34 + i * 3),
    for (var i = 0; i <= 14; i++)
      Offset(22 + chance.nextDouble() * 22, 420 - i * 22.0),
  ];
  final tear = Path()..addPolygon(edge, true);
  c
    ..drawPath(
      tear.shift(const Offset(3, 6)),
      Paint()
        ..color = const Color(0x77301c00)
        ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 7),
    )
    ..drawPath(tear, fill(const Color(0xfffaf0d6)))
    ..save()
    ..clipPath(tear)
    ..drawPath(tear.shift(const Offset(-7, 9)), fill(const Color(0xffe6d6b2)))
    ..restore();
  final flap = Path()
    ..moveTo(250, 404)
    ..quadraticBezierTo(318, 408, 372, 380)
    ..quadraticBezierTo(352, 470, 296, 508)
    ..quadraticBezierTo(262, 470, 250, 404);
  c
    ..drawPath(
      flap.shift(const Offset(5, 9)),
      Paint()
        ..color = const Color(0x66301c00)
        ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 8),
    )
    ..drawPath(flap, fill(const Color(0xffefe0ba)));
  grain(c, s, 11);
}

void barredWindow(Canvas c, Size s) {
  wash(c, s, const [Color(0xff4b3a12), Color(0xff2a1f0b)]);
  paper(c, s, cell: 58, deep: .34);
  const pane = Rect.fromLTRB(118, 232, 302, 474);
  glow(c, pane.center, 300, const Color(0x59bcd0ea));
  c
    ..drawRect(pane.inflate(13), fill(const Color(0xff1d150a)))
    ..drawRect(
      pane,
      Paint()
        ..shader = const LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [Color(0xff274a78), Color(0xffa8c4de)],
        ).createShader(pane),
    )
    ..drawCircle(const Offset(246, 296), 27, fill(const Color(0xfffbf6df)));
  c
    ..save()
    ..clipRect(pane)
    ..drawPath(
      ridge(const Size(420, 480), 440, 34, 6, steps: 12),
      fill(const Color(0xff17304f)),
    )
    ..restore();
  for (var i = 1; i < 5; i++) {
    final x = pane.left + pane.width * i / 5;
    c.drawLine(
      Offset(x, pane.top),
      Offset(x, pane.bottom),
      stroke(const Color(0xff1d150a), 7),
    );
  }
  for (var i = 0; i < 5; i++) {
    final x = pane.left + pane.width * i / 5;
    c.drawPath(
      Path()
        ..moveTo(x + 5, 520)
        ..lineTo(x + 32, 520)
        ..lineTo(x + 32 + (i - 1) * 26 - 30, s.height)
        ..lineTo(x - 8 + (i - 2) * 26 - 30, s.height)
        ..close(),
      fill(const Color(0x4dc9dcf0)),
    );
  }
  grain(c, s, 12);
}

void creepingVines(Canvas c, Size s) {
  wash(c, s, const [Color(0xff14241d), Color(0xff0b1511)]);
  final chance = math.Random(9);
  for (final side in [1.0, -1.0]) {
    c
      ..save()
      ..translate(side > 0 ? 0 : s.width, 0)
      ..scale(side, 1);
    for (var i = 0; i < 7; i++) {
      final from = Offset(-10, 60 + i * 96.0);
      final to = Offset(96 + chance.nextDouble() * 64, from.dy - 74);
      c.drawPath(
        Path()
          ..moveTo(from.dx, from.dy)
          ..cubicTo(60, from.dy + 34, 170, from.dy + 6, to.dx, to.dy)
          ..cubicTo(
            to.dx - 34,
            to.dy - 40,
            to.dx - 74,
            to.dy + 8,
            60,
            to.dy + 34,
          ),
        stroke(const Color(0xffc99a2e), 5),
      );
      for (var leaf = 0; leaf < 5; leaf++) {
        final at = Offset(22 + leaf * 26.0, from.dy + 14 - leaf * leaf * 3.0);
        c
          ..save()
          ..translate(at.dx, at.dy)
          ..rotate(leaf.isEven ? -.9 : 2.2)
          ..drawOval(
            const Rect.fromLTWH(-7, -30, 14, 30),
            fill(leaf.isEven ? const Color(0xff8a8f34) : _ochre),
          )
          ..restore();
      }
      c
        ..drawCircle(to, 19, fill(const Color(0xffe8bb45)))
        ..drawCircle(to, 11, fill(const Color(0xfffaf0d6)))
        ..drawCircle(to, 5.5, fill(const Color(0xff14241d)));
    }
    c.restore();
  }
  c
    ..drawOval(
      Rect.fromCenter(center: const Offset(210, 312), width: 318, height: 236),
      fill(const Color(0xff0f1c16)),
    )
    ..drawOval(
      Rect.fromCenter(center: const Offset(210, 312), width: 298, height: 216),
      stroke(const Color(0xffc99a2e), 2.5),
    );
  grain(c, s, 13, strength: .05);
}

void yellowRoom(Canvas c, Size s) {
  wash(c, s, const [Color(0xffe5b43f), Color(0xffd39b2a)]);
  for (var i = 0; i < 12; i++) {
    c.drawRect(
      Rect.fromLTWH(i * 36.0, 0, 15, 452),
      fill(const Color(0x33a3620c)),
    );
  }
  c
    ..drawPath(
      Path()
        ..moveTo(300, 250)
        ..lineTo(420, 214)
        ..lineTo(420, 430)
        ..lineTo(300, 440)
        ..close(),
      fill(const Color(0x66fff3c4)),
    )
    ..drawRect(
      Rect.fromLTRB(0, 452, s.width, s.height),
      fill(const Color(0xff7c3f1d)),
    )
    ..drawRect(
      Rect.fromLTRB(0, 440, s.width, 454),
      fill(const Color(0xfff3e4bd)),
    );
  final iron = stroke(const Color(0xff24180f), 7);
  for (final (x, top) in [(84.0, 330.0), (322.0, 376.0)]) {
    c
      ..drawLine(Offset(x, top), Offset(x, 548), iron)
      ..drawCircle(Offset(x, top - 4), 8, fill(const Color(0xff24180f)));
  }
  c
    ..drawPath(
      Path()
        ..moveTo(84, 352)
        ..quadraticBezierTo(60, 332, 40, 358)
        ..lineTo(40, 520),
      iron,
    )
    ..drawRRect(
      RRect.fromRectAndRadius(
        const Rect.fromLTRB(80, 450, 326, 512),
        const Radius.circular(10),
      ),
      fill(const Color(0xfff6ead0)),
    )
    ..drawRRect(
      RRect.fromRectAndRadius(
        const Rect.fromLTRB(92, 428, 164, 462),
        const Radius.circular(12),
      ),
      fill(const Color(0xfffffaf0)),
    )
    ..drawRect(
      const Rect.fromLTRB(182, 450, 326, 512),
      fill(const Color(0xff31565a)),
    );
  grain(c, s, 14);
}
