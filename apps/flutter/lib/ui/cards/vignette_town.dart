import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import 'shell.dart';
import 'vignette.dart';

extension TownVignettes on VignettePainter {
  void paintRoom(Canvas canvas, double w, double h, double u) {
    drawSky(canvas, w, h, const [
      Color(0xff120c18),
      Color(0xff1c1220),
      Color(0xff0a060b),
    ]);
    final frame = Rect.fromCenter(
      center: Offset(w * .56, h * .33),
      width: u * .5,
      height: u * .82,
    );
    Path arch(Rect r) => Path()
      ..moveTo(r.left, r.bottom)
      ..lineTo(r.left, r.top + r.width * .5)
      ..arcToPoint(
        Offset(r.right, r.top + r.width * .5),
        radius: Radius.circular(r.width / 2),
      )
      ..lineTo(r.right, r.bottom)
      ..close();
    canvas.save();
    canvas.clipPath(arch(frame));
    canvas.drawRect(
      frame,
      Paint()
        ..shader = ui.Gradient.linear(
          frame.topCenter,
          frame.bottomCenter,
          const [Color(0xff1a2c5e), Color(0xff6b8fc4)],
        ),
    );
    drawStars(canvas, w, h * .5, 90);
    drawMoon(
      canvas,
      Offset(w * .63, h * .24),
      u * .09,
      const Color(0xfff4f3ff),
    );
    final hover = Offset(
      w * .5 + wave(turn * 2) * u * .05,
      h * .36 + wave(turn * 4, .25) * u * .025,
    );
    drawBat(canvas, hover, u * .115, math.sin(turn * 300));
    for (final side in [-1, 1]) {
      canvas.drawCircle(
        hover + Offset(side * u * .009, u * .008),
        u * .0045,
        Paint()
          ..color = const Color(0xffff5545)
          ..maskFilter = const MaskFilter.blur(BlurStyle.solid, 4),
      );
    }
    canvas.restore();
    final bar = Paint()
      ..color = const Color(0xff0c0710)
      ..style = PaintingStyle.stroke
      ..strokeWidth = u * .016;
    canvas.drawPath(arch(frame), bar..strokeWidth = u * .03);
    bar.strokeWidth = u * .011;
    canvas.drawLine(frame.topCenter, frame.bottomCenter, bar);
    for (final y in [.34, .56, .78]) {
      canvas.drawLine(
        Offset(frame.left, frame.top + frame.height * y),
        Offset(frame.right, frame.top + frame.height * y),
        bar,
      );
    }
    final beam = Path()
      ..moveTo(frame.left, frame.bottom)
      ..lineTo(frame.right, frame.bottom)
      ..lineTo(w * .62, h * .92)
      ..lineTo(-w * .12, h * .92)
      ..close();
    canvas.drawPath(
      beam,
      Paint()
        ..shader = ui.Gradient.linear(
          Offset(0, frame.bottom),
          Offset(0, h * .9),
          const [Color(0x597fa8e8), Color(0x007fa8e8)],
        )
        ..maskFilter = MaskFilter.blur(BlurStyle.normal, u * .025),
    );
    for (final side in [-1.0, 1.0]) {
      final edge = side < 0 ? frame.left - u * .05 : frame.right + u * .05;
      final sway = wave(turn * 3, side * .2) * u * .035;
      final cloth = Path()
        ..moveTo(edge + side * u * .12, frame.top - u * .04)
        ..lineTo(edge - side * u * .12, frame.top - u * .04)
        ..cubicTo(
          edge - side * u * .1,
          frame.center.dy,
          edge - side * u * .02 + sway,
          frame.center.dy + u * .1,
          edge - side * u * .1 + sway,
          frame.bottom + u * .14,
        )
        ..lineTo(edge + side * u * .14, frame.bottom + u * .16)
        ..close();
      canvas.drawPath(
        cloth,
        Paint()
          ..shader = ui.Gradient.linear(
            Offset(edge - u * .12, 0),
            Offset(edge + u * .12, 0),
            const [
              Color(0xff4a1622),
              Color(0xff7c2836),
              Color(0xff351019),
              Color(0xff642130),
            ],
            const [0, .35, .6, 1],
          ),
      );
    }
    final random = math.Random(2);
    for (var i = 0; i < 40; i++) {
      final drift = (turn + random.nextDouble()) % 1;
      final at = Offset(
        w * (.1 + .6 * random.nextDouble()) +
            wave(turn, random.nextDouble()) * 14,
        frame.bottom + (h * .85 - frame.bottom) * drift,
      );
      canvas.drawCircle(
        at,
        .8 + random.nextDouble(),
        Paint()
          ..color = const Color(0xffcfe0ff)
              .withValues(alpha: math.sin(drift * math.pi) * .5),
      );
    }
  }

  void paintCity(Canvas canvas, double w, double h, double u) {
    drawSky(canvas, w, h, const [
      Color(0xff14161c),
      Color(0xff3a3a36),
      Color(0xff8a6e44),
      Color(0xff1a1510),
    ]);
    final random = math.Random(21);
    for (final (depth, tone) in [
      (0, const Color(0xff4b4334)),
      (1, const Color(0xff2a251f)),
      (2, const Color(0xff14110f)),
    ]) {
      var x = -u * .1;
      while (x < w) {
        final width = u * (.13 + random.nextDouble() * .1 + depth * .04);
        final gapInMiddle = depth == 2 && x > w * .22 && x < w * .7;
        final tall = u * (.32 + random.nextDouble() * .2 + depth * .16);
        final base = h * .64;
        if (!gapInMiddle) {
          final box = Rect.fromLTRB(x, base - tall, x + width, h);
          canvas.drawRect(box, Paint()..color = tone);
          canvas.drawRect(
            Rect.fromLTWH(
              x + width * .2,
              base - tall - u * .04,
              u * .022,
              u * .05,
            ),
            Paint()..color = tone,
          );
          for (
            var wy = box.top + u * .04;
            wy < base - u * .06;
            wy += u * .062
          ) {
            for (
              var wx = x + u * .022;
              wx < x + width - u * .025;
              wx += u * .04
            ) {
              if (random.nextDouble() > .38) continue;
              final glow = .45 + .2 * wave(turn * 2, random.nextDouble());
              canvas.drawRect(
                Rect.fromLTWH(wx, wy, u * .013, u * .024),
                Paint()
                  ..color = const Color(0xffffc874)
                      .withValues(alpha: glow * (depth + 1) / 3),
              );
            }
          }
        }
        x += width + 1;
      }
      drawMist(
        canvas,
        w,
        h * (.5 + depth * .05),
        h * .13,
        const Color(0x44d6ad6b),
        depth * .3,
      );
    }
    canvas.drawRect(
      Rect.fromLTRB(0, h * .66, w, h),
      Paint()
        ..shader = ui.Gradient.linear(
          Offset(0, h * .66),
          Offset(0, h * .85),
          const [Color(0xff4d3d27), Color(0xff0c0a08)],
        ),
    );
    for (final (x, scale) in [(.44, .4), (.62, .55), (.24, .8), (.87, 1.15)]) {
      final base = h * (.655 + .075 * scale), tall = u * .5 * scale;
      final at = Offset(w * x, base - tall);
      canvas.drawCircle(
        at,
        u * .3 * scale,
        Paint()
          ..shader = RadialGradient(
            colors: [
              const Color(0xffffd38a)
                  .withValues(alpha: .55 + .06 * wave(turn * 11, x)),
              const Color(0x00ffb14e),
            ],
          ).createShader(Rect.fromCircle(center: at, radius: u * .3 * scale)),
      );
      final ink = Paint()..color = const Color(0xff0a0807);
      canvas.drawRect(
        Rect.fromLTRB(
          at.dx - u * .008 * scale,
          at.dy + u * .03 * scale,
          at.dx + u * .008 * scale,
          base,
        ),
        ink,
      );
      canvas.drawRect(
        Rect.fromCenter(
          center: Offset(at.dx, base),
          width: u * .05 * scale,
          height: u * .02 * scale,
        ),
        ink,
      );
      canvas.drawPath(
        Path()
          ..moveTo(at.dx - u * .032 * scale, at.dy - u * .038 * scale)
          ..lineTo(at.dx, at.dy - u * .07 * scale)
          ..lineTo(at.dx + u * .032 * scale, at.dy - u * .038 * scale)
          ..close(),
        ink,
      );
      canvas.drawRect(
        Rect.fromCenter(
          center: at,
          width: u * .036 * scale,
          height: u * .062 * scale,
        ),
        Paint()..color = const Color(0xfffff0c9),
      );
    }
    final man = Offset(w * .5, h * .725);
    final s = u * .2;
    final coat = Paint()..color = const Color(0xff060405);
    canvas.drawPath(
      Path()
        ..moveTo(man.dx - s * .19, man.dy)
        ..quadraticBezierTo(
          man.dx - s * .2,
          man.dy - s * .6,
          man.dx - s * .13,
          man.dy - s * .77,
        )
        ..lineTo(man.dx + s * .13, man.dy - s * .77)
        ..quadraticBezierTo(
          man.dx + s * .2,
          man.dy - s * .6,
          man.dx + s * .21,
          man.dy,
        )
        ..close(),
      coat,
    );
    canvas.drawCircle(man - Offset(0, s * .87), s * .085, coat);
    canvas.drawRect(
      Rect.fromLTRB(
        man.dx - s * .08,
        man.dy - s * 1.14,
        man.dx + s * .08,
        man.dy - s * .92,
      ),
      coat,
    );
    canvas.drawRect(
      Rect.fromLTRB(
        man.dx - s * .14,
        man.dy - s * .95,
        man.dx + s * .14,
        man.dy - s * .92,
      ),
      coat,
    );
    canvas.drawPath(
      Path()
        ..moveTo(man.dx - s * .18, man.dy)
        ..lineTo(man.dx + s * .2, man.dy)
        ..lineTo(man.dx + s * .5, man.dy + s * 1.1)
        ..lineTo(man.dx - s * .1, man.dy + s * 1.1)
        ..close(),
      Paint()
        ..color = const Color(0x80050304)
        ..maskFilter = MaskFilter.blur(BlurStyle.normal, s * .08),
    );
    drawMist(canvas, w, h * .72, h * .08, const Color(0x2effd9a0), .15);
  }
}
