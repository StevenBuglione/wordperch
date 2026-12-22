import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import 'shell.dart';
import 'vignette.dart';

extension NightVignettes on VignettePainter {
  void paintSea(Canvas canvas, double w, double h, double u) {
    drawSky(canvas, w, h, const [
      Color(0xff070d14),
      Color(0xff14303b),
      Color(0xff3b6a6d),
      Color(0xff17343c),
    ]);
    final beat = (turn * 4) % 1;
    final flash = beat < .05
        ? 1 - beat / .05
        : beat > .08 && beat < .11
        ? .7
        : 0.0;
    final light = Offset(w * .7, h * .2);
    drawMoon(canvas, light, u * .07, const Color(0xffcfe9e6));
    drawMist(canvas, w, h * .16, h * .13, const Color(0xcc0b1820), .2);
    drawMist(canvas, w, h * .26, h * .11, const Color(0xb3112730), .6);
    if (flash > 0) {
      canvas.drawRect(
        Rect.fromLTWH(0, 0, w, h),
        Paint()..color = const Color(0xffcdeeff).withValues(alpha: flash * .2),
      );
      final bolt = Path()..moveTo(w * .2, 0);
      for (final (x, y) in [
        (.25, .1),
        (.2, .16),
        (.28, .27),
        (.24, .32),
        (.31, .45),
      ]) {
        bolt.lineTo(w * x, h * y);
      }
      canvas.drawPath(
        bolt,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 2
          ..color = Colors.white.withValues(alpha: flash)
          ..maskFilter = const MaskFilter.blur(BlurStyle.solid, 6),
      );
    }
    drawWaves(canvas, w, h, h * .54, h * .012, const Color(0xff1f474e), 1, 0);
    final rock = wave(turn * 5) * .07;
    canvas.save();
    canvas.translate(w * .46, h * .56 + wave(turn * 5, .2) * u * .018);
    canvas.rotate(rock - .05);
    final ink = Paint()..color = const Color(0xff050b0f);
    canvas.drawPath(
      Path()
        ..moveTo(-u * .3, -u * .075)
        ..quadraticBezierTo(-u * .23, u * .07, -u * .13, u * .08)
        ..lineTo(u * .16, u * .08)
        ..quadraticBezierTo(u * .27, u * .03, u * .33, -u * .1)
        ..lineTo(u * .24, -u * .045)
        ..lineTo(-u * .2, -u * .035)
        ..close(),
      ink,
    );
    final rope = Paint()
      ..color = const Color(0xff050b0f)
      ..strokeWidth = u * .004;
    for (final (x, tall) in [(-.12, .46), (.09, .52)]) {
      final top = Offset(x * u, -tall * u);
      canvas.drawLine(
        Offset(x * u, 0),
        top,
        Paint()
          ..color = const Color(0xff050b0f)
          ..strokeWidth = u * .011,
      );
      canvas.drawLine(top, Offset(u * .31, -u * .09), rope);
      canvas.drawLine(top, Offset(-u * .29, -u * .07), rope);
      final puff = .022 + .012 * wave(turn * 6, x);
      for (final (y, half, drop) in [(.93, .09, .13), (.62, .115, .18)]) {
        final sail = Path()
          ..moveTo((x - half) * u, -tall * y * u)
          ..lineTo((x + half) * u, -tall * y * u)
          ..quadraticBezierTo(
            (x + half + puff) * u,
            (-tall * y + drop * .5) * u,
            (x + half * .92) * u,
            (-tall * y + drop) * u,
          )
          ..lineTo((x + half * .4) * u, (-tall * y + drop * .86) * u)
          ..lineTo((x + half * .1) * u, (-tall * y + drop * 1.04) * u)
          ..lineTo((x - half * .5) * u, (-tall * y + drop * .8) * u)
          ..lineTo((x - half * .9) * u, (-tall * y + drop) * u)
          ..close();
        canvas.drawPath(sail, Paint()..color = const Color(0xff0c1a20));
      }
    }
    canvas.drawCircle(
      Offset(-u * .24, -u * .1),
      u * .03,
      Paint()
        ..color = const Color(0xffffb45e).withValues(alpha: .75)
        ..maskFilter = MaskFilter.blur(BlurStyle.normal, u * .016),
    );
    canvas.restore();
    drawWaves(
      canvas,
      w,
      h,
      h * .605,
      h * .016,
      const Color(0xff12303a),
      2,
      1.4,
    );
    drawWaves(canvas, w, h, h * .67, h * .02, const Color(0xff0b2029), 2, 3.6);
    drawWaves(canvas, w, h, h * .76, h * .024, const Color(0xff06141b), 3, 5.1);
    final random = math.Random(3);
    final rain = Paint()
      ..color = const Color(0x3bd8f2f5)
      ..strokeWidth = 1;
    for (var i = 0; i < 90; i++) {
      final fall = (turn * (14 + i % 5) + random.nextDouble()) % 1;
      final x = random.nextDouble() * w * 1.25 - fall * w * .16;
      final y = fall * h * 1.1 - h * .05;
      canvas.drawLine(Offset(x, y), Offset(x - 3.5, y + 17), rain);
    }
  }

  void paintCliff(Canvas canvas, double w, double h, double u) {
    drawSky(canvas, w, h, const [
      Color(0xff060a1a),
      Color(0xff152a52),
      Color(0xff4c6fa1),
      Color(0xff0d1c33),
    ]);
    drawStars(canvas, w, h * .42, 80);
    final moon = Offset(w * .3, h * .22);
    drawMoon(canvas, moon, u * .16, const Color(0xffe9f1ff));
    final sea = h * .55;
    canvas.drawRect(
      Rect.fromLTRB(0, sea, w, h),
      Paint()
        ..shader = ui.Gradient.linear(Offset(0, sea), Offset(0, h * .8), const [
          Color(0xff35558a),
          Color(0xff070f1f),
        ]),
    );
    final random = math.Random(5);
    for (var i = 0; i < 70; i++) {
      final depth = random.nextDouble();
      final y = sea + 3 + depth * h * .22;
      final spread = u * (.05 + depth * .17);
      final x = moon.dx + (random.nextDouble() - .5) * 2 * spread;
      final shine = .5 + .5 * wave(turn * 9, random.nextDouble());
      canvas.drawLine(
        Offset(x - 4 - depth * 8, y),
        Offset(x + 4 + depth * 8, y),
        Paint()
          ..strokeWidth = 1.3
          ..strokeCap = StrokeCap.round
          ..color = const Color(0xffe4eeff).withValues(alpha: shine * .75),
      );
    }
    drawMist(canvas, w, sea, h * .05, const Color(0x4bbcd2f5), .3);
    final ink = Paint()..color = const Color(0xff050812);
    final top = h * .555;
    canvas.drawPath(
      Path()
        ..moveTo(w, top - u * .05)
        ..lineTo(w * .62, top - u * .02)
        ..quadraticBezierTo(w * .47, top + u * .01, w * .4, top + u * .06)
        ..lineTo(w * .36, h * .66)
        ..lineTo(w * .25, h * .74)
        ..lineTo(w * .16, h)
        ..lineTo(w, h)
        ..close(),
      ink,
    );
    final ax = w * .72, ground = top - u * .02;
    final ruin = Path()
      ..moveTo(ax, ground)
      ..lineTo(ax, ground - u * .24)
      ..lineTo(ax + u * .035, ground - u * .34)
      ..lineTo(ax + u * .05, ground - u * .25)
      ..lineTo(ax + u * .15, ground - u * .25)
      ..lineTo(ax + u * .165, ground - u * .31)
      ..lineTo(ax + u * .18, ground - u * .19)
      ..lineTo(ax + u * .27, ground - u * .16)
      ..lineTo(ax + u * .3, ground - u * .09)
      ..lineTo(ax + u * .42, ground - u * .07)
      ..lineTo(ax + u * .42, ground + u * .02)
      ..close();
    Path arch(double x, double y, double aw, double ah) => Path()
      ..moveTo(ax + x * u, ground - y * u)
      ..lineTo(ax + x * u, ground - (y + ah * .6) * u)
      ..quadraticBezierTo(
        ax + x * u,
        ground - (y + ah * .85) * u,
        ax + (x + aw / 2) * u,
        ground - (y + ah) * u,
      )
      ..quadraticBezierTo(
        ax + (x + aw) * u,
        ground - (y + ah * .85) * u,
        ax + (x + aw) * u,
        ground - (y + ah * .6) * u,
      )
      ..lineTo(ax + (x + aw) * u, ground - y * u)
      ..close();
    var cut = ruin;
    for (final (x, y, aw, ah) in [
      (.055, .1, .025, .11),
      (.09, .1, .025, .12),
      (.125, .1, .025, .11),
      (.06, .02, .035, .065),
      (.11, .02, .035, .065),
      (.2, .02, .04, .1),
      (.255, .02, .03, .07),
    ]) {
      cut = Path.combine(PathOperation.difference, cut, arch(x, y, aw, ah));
    }
    canvas.drawPath(cut, ink);
    final seat = Offset(w * .53, top - u * .012);
    canvas.drawRect(
      Rect.fromLTWH(seat.dx - u * .045, seat.dy - u * .024, u * .1, u * .009),
      ink,
    );
    canvas.drawRect(
      Rect.fromLTWH(seat.dx - u * .035, seat.dy - u * .02, u * .008, u * .04),
      ink,
    );
    canvas.drawRect(
      Rect.fromLTWH(seat.dx + u * .035, seat.dy - u * .02, u * .008, u * .04),
      ink,
    );
    final pale = Paint()..color = const Color(0xfff3f6ff);
    canvas.drawPath(
      Path()
        ..moveTo(seat.dx - u * .02, seat.dy - u * .02)
        ..lineTo(seat.dx - u * .008, seat.dy - u * .066)
        ..lineTo(seat.dx + u * .012, seat.dy - u * .066)
        ..lineTo(seat.dx + u * .03, seat.dy + u * .015)
        ..close(),
      pale,
    );
    canvas.drawCircle(seat + Offset(u * .002, -u * .079), u * .0125, pale);
    final sway = wave(turn * 2) * u * .004;
    canvas.drawPath(
      Path()
        ..moveTo(seat.dx + u * .012, seat.dy + u * .012)
        ..quadraticBezierTo(
          seat.dx + u * .05 + sway,
          seat.dy - u * .09,
          seat.dx + u * .02 + sway,
          seat.dy - u * .125,
        )
        ..quadraticBezierTo(
          seat.dx + u * .05,
          seat.dy - u * .15,
          seat.dx + u * .068,
          seat.dy - u * .105,
        )
        ..quadraticBezierTo(
          seat.dx + u * .1,
          seat.dy - u * .05,
          seat.dx + u * .085,
          seat.dy + u * .015,
        )
        ..close(),
      Paint()..color = const Color(0xff020308),
    );
    canvas.drawCircle(
      seat + Offset(u * .037 + sway, -u * .117),
      u * .0032,
      Paint()
        ..color = const Color(0xffff4a3d)
        ..maskFilter = const MaskFilter.blur(BlurStyle.solid, 3),
    );
  }
}
