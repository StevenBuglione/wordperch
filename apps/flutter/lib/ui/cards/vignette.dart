import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import 'shell.dart';
import 'vignette_night.dart';
import 'vignette_town.dart';

class Vignette extends StatelessWidget {
  const Vignette(this.scene, {super.key});
  final String scene;

  @override
  Widget build(BuildContext context) => ClipRect(
    child: RepaintBoundary(
      child: Ambient(
        seconds: 24,
        builder: (context, turn, _) => CustomPaint(
          size: Size.infinite,
          painter: VignettePainter(scene, turn),
        ),
      ),
    ),
  );
}

class VignettePainter extends CustomPainter {
  VignettePainter(this.scene, this.turn);
  final String scene;
  final double turn;

  @override
  void paint(Canvas canvas, Size size) {
    final w = size.width, h = size.height;
    final u = math.min(w, h * .62);
    switch (scene) {
      case 'sea':
        paintSea(canvas, w, h, u);
      case 'cliff':
        paintCliff(canvas, w, h, u);
      case 'room':
        paintRoom(canvas, w, h, u);
      case 'city':
        paintCity(canvas, w, h, u);
      default:
        paintCastle(canvas, w, h, u);
    }
  }

  void drawSky(Canvas canvas, double w, double h, List<Color> colors) {
    final area = Rect.fromLTWH(0, 0, w, h);
    canvas.drawRect(
      area,
      Paint()
        ..shader = LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: colors,
        ).createShader(area),
    );
  }

  void drawStars(Canvas canvas, double w, double h, int count) {
    final random = math.Random(11);
    for (var i = 0; i < count; i++) {
      final at = Offset(
        random.nextDouble() * w,
        math.pow(random.nextDouble(), 1.6) * h,
      );
      final shine = .25 + .55 * (.5 + .5 * wave(turn * 5, random.nextDouble()));
      canvas.drawCircle(
        at,
        .5 + random.nextDouble() * .9,
        Paint()..color = Colors.white.withValues(alpha: shine * .8),
      );
    }
  }

  void drawMoon(Canvas canvas, Offset at, double r, Color light) {
    for (final (scale, alpha) in [(5.2, .10), (2.7, .20), (1.5, .32)]) {
      canvas.drawCircle(
        at,
        r * scale,
        Paint()
          ..shader = RadialGradient(
            colors: [
              light.withValues(alpha: alpha),
              light.withValues(alpha: 0),
            ],
          ).createShader(Rect.fromCircle(center: at, radius: r * scale)),
      );
    }
    canvas.drawCircle(
      at,
      r,
      Paint()
        ..shader = RadialGradient(
          center: const Alignment(-.35, -.4),
          radius: 1.2,
          colors: [Colors.white, light, Color.lerp(light, Colors.black, .28)!],
          stops: const [0, .55, 1],
        ).createShader(Rect.fromCircle(center: at, radius: r)),
    );
    canvas.save();
    canvas.clipPath(Path()..addOval(Rect.fromCircle(center: at, radius: r)));
    final stain = Paint()
      ..color = Color.lerp(light, Colors.black, .5)!.withValues(alpha: .13)
      ..maskFilter = MaskFilter.blur(BlurStyle.normal, r * .07);
    for (final (x, y, s) in [
      (-.3, -.1, .3),
      (.25, -.35, .2),
      (.2, .3, .34),
      (-.4, .45, .16),
    ]) {
      canvas.drawCircle(at + Offset(x * r, y * r), s * r, stain);
    }
    canvas.restore();
  }

  Path drawRidge(
    double w,
    double h,
    double base,
    double amp,
    double seed, {
    double shift = 0,
  }) {
    final path = Path()..moveTo(0, h);
    for (var x = 0.0; x <= w + 6; x += 6) {
      final t = x / w * 6.28;
      final y =
          math.sin(t * 1.3 + seed + shift) * .5 +
          math.sin(t * 2.9 + seed * 2.1 + shift) * .3 +
          math.sin(t * 6.7 + seed * 4.3) * .14 +
          math.sin(t * 15.1 + seed * 1.7) * .06;
      path.lineTo(x, base + y * amp);
    }
    return path
      ..lineTo(w + 6, h)
      ..close();
  }

  void drawMist(
    Canvas canvas,
    double w,
    double y,
    double depth,
    Color color,
    double phase,
  ) {
    for (var i = 0; i < 3; i++) {
      final x = w * (.15 + .35 * i) + wave(turn, phase + i * .3) * w * .16;
      final area = Rect.fromCenter(
        center: Offset(x, y + i * 6),
        width: w * .95,
        height: depth,
      );
      canvas.drawOval(
        area,
        Paint()
          ..shader = RadialGradient(
            colors: [color, color.withValues(alpha: 0)],
          ).createShader(Rect.fromCircle(center: area.center, radius: w * .47))
          ..maskFilter = MaskFilter.blur(BlurStyle.normal, depth * .22),
      );
    }
  }

  void drawBat(Canvas canvas, Offset at, double s, double flap) {
    final lift = flap * s * .55;
    final path = Path()
      ..moveTo(at.dx, at.dy)
      ..quadraticBezierTo(
        at.dx + s * .45,
        at.dy - lift - s * .1,
        at.dx + s,
        at.dy - lift,
      )
      ..quadraticBezierTo(
        at.dx + s * .72,
        at.dy + s * .1 - lift * .3,
        at.dx + s * .5,
        at.dy + s * .12,
      )
      ..quadraticBezierTo(
        at.dx + s * .25,
        at.dy + s * .06,
        at.dx,
        at.dy + s * .28,
      )
      ..quadraticBezierTo(
        at.dx - s * .25,
        at.dy + s * .06,
        at.dx - s * .5,
        at.dy + s * .12,
      )
      ..quadraticBezierTo(
        at.dx - s * .72,
        at.dy + s * .1 - lift * .3,
        at.dx - s,
        at.dy - lift,
      )
      ..quadraticBezierTo(at.dx - s * .45, at.dy - lift - s * .1, at.dx, at.dy);
    canvas.drawPath(path, Paint()..color = const Color(0xff09060c));
  }

  void paintCastle(Canvas canvas, double w, double h, double u) {
    drawSky(canvas, w, h, const [
      Color(0xff0b0d1f),
      Color(0xff2a1a3a),
      Color(0xff7a2b39),
      Color(0xffb8503f),
    ]);
    drawStars(canvas, w, h * .36, 60);
    final moon = Offset(w * .66, h * .25);
    drawMoon(canvas, moon, u * .135, const Color(0xffffe3c2));
    drawMist(canvas, w, h * .31, h * .035, const Color(0x5a2a1a3a), .1);
    canvas.drawPath(
      drawRidge(w, h, h * .52, h * .035, 1.2),
      Paint()..color = const Color(0xff6b2a3b),
    );
    drawMist(canvas, w, h * .55, h * .06, const Color(0x55ff9a78), .4);
    canvas.drawPath(
      drawRidge(w, h, h * .585, h * .04, 3.1),
      Paint()..color = const Color(0xff41192c),
    );
    final cx = w * .4, foot = h * .56;
    final dark = Paint()..color = const Color(0xff180b18);
    final crag = Path()
      ..moveTo(cx - u * .62, h)
      ..lineTo(cx - u * .4, h * .7)
      ..lineTo(cx - u * .34, h * .655)
      ..lineTo(cx - u * .24, foot + u * .02)
      ..lineTo(cx + u * .26, foot + u * .01)
      ..lineTo(cx + u * .32, h * .64)
      ..lineTo(cx + u * .45, h * .69)
      ..lineTo(cx + u * .74, h)
      ..close();
    canvas.drawPath(crag, dark);
    void tower(double x, double width, double height, {bool roof = true}) {
      final left = cx + x * u, top = foot - height * u, tw = width * u;
      canvas.drawRect(
        Rect.fromLTRB(left, top, left + tw, foot + u * .05),
        dark,
      );
      if (roof) {
        canvas.drawPath(
          Path()
            ..moveTo(left - tw * .16, top)
            ..lineTo(left + tw / 2, top - tw * 1.75)
            ..lineTo(left + tw * 1.16, top)
            ..close(),
          dark,
        );
      } else {
        for (var i = 0; i < 4; i++) {
          canvas.drawRect(
            Rect.fromLTWH(
              left + tw * i / 4 + tw * .03,
              top - tw * .1,
              tw * .14,
              tw * .11,
            ),
            dark,
          );
        }
      }
    }

    tower(-.23, .1, .2);
    tower(-.15, .2, .13, roof: false);
    tower(-.05, .085, .36);
    tower(.03, .14, .19, roof: false);
    tower(.12, .075, .29);
    tower(.18, .07, .15);
    final flicker = .72 + .28 * wave(turn * 9) * wave(turn * 23);
    void lit(double x, double y, [double s = 1]) {
      final at = Offset(cx + x * u, foot - y * u);
      canvas.drawCircle(
        at,
        u * .045 * s,
        Paint()
          ..color = const Color(0xffffb14e).withValues(alpha: .34 * flicker)
          ..maskFilter = MaskFilter.blur(BlurStyle.normal, u * .022),
      );
      canvas.drawRRect(
        RRect.fromRectAndCorners(
          Rect.fromCenter(
            center: at,
            width: u * .013 * s,
            height: u * .026 * s,
          ),
          topLeft: const Radius.circular(9),
          topRight: const Radius.circular(9),
        ),
        Paint()
          ..color = const Color(0xffffd68a)
              .withValues(alpha: .7 + .3 * flicker),
      );
    }

    lit(-.007, .3);
    lit(.157, .23, .8);
    lit(-.18, .14, .8);
    drawMist(canvas, w, h * .66, h * .07, const Color(0x40d9685a), .7);
    canvas.drawPath(
      drawRidge(w, h, h * .76, h * .035, 5.2),
      Paint()..color = const Color(0xff10070f),
    );
    drawPines(canvas, w, h, h * .79, u);
    for (var i = 0; i < 6; i++) {
      final t = (turn * 1 + i * .171) % 1;
      final at = Offset(
        w * (1.1 - 1.25 * t),
        h * (.2 + .035 * i) + math.sin(t * 13 + i) * h * .022,
      );
      drawBat(
        canvas,
        at,
        u * (.022 + .006 * (i % 3)),
        math.sin(turn * 460 + i * 2),
      );
    }
  }

  void drawPines(Canvas canvas, double w, double h, double base, double u) {
    final random = math.Random(8);
    final ink = Paint()..color = const Color(0xff070308);
    canvas.drawRect(Rect.fromLTRB(0, base + u * .06, w, h), ink);
    for (
      var x = -10.0;
      x < w + 10;
      x += u * (.035 + random.nextDouble() * .03)
    ) {
      final tall = u * (.11 + random.nextDouble() * .13);
      final half = tall * .19;
      final y = base + u * .08;
      final tree = Path()..moveTo(x, y - tall);
      for (var k = 1; k <= 4; k++) {
        tree
          ..lineTo(x + half * k / 4 * 1.15, y - tall * (1 - k / 4))
          ..lineTo(x + half * k / 4 * .6, y - tall * (1 - k / 4));
      }
      for (var k = 4; k >= 1; k--) {
        tree
          ..lineTo(x - half * k / 4 * .6, y - tall * (1 - k / 4))
          ..lineTo(x - half * k / 4 * 1.15, y - tall * (1 - k / 4));
      }
      canvas.drawPath(tree..close(), ink);
    }
  }

  void drawWaves(
    Canvas canvas,
    double w,
    double h,
    double y,
    double amp,
    Color color,
    int speed,
    double seed,
  ) {
    final path = Path()..moveTo(0, h);
    for (var x = 0.0; x <= w + 5; x += 5) {
      final t = x / w * math.pi * 2;
      final s =
          math.sin(t * 2 + turn * math.pi * 2 * speed + seed) * .6 +
          math.sin(t * 5 - turn * math.pi * 2 * speed * 2 + seed) * .3;
      path.lineTo(x, y + s * amp);
    }
    path
      ..lineTo(w + 5, h)
      ..close();
    canvas.drawPath(
      path,
      Paint()
        ..shader = ui.Gradient.linear(
          Offset(0, y - amp),
          Offset(0, y + h * .16),
          [Color.lerp(color, const Color(0xffa8dfe6), .24)!, color],
        ),
    );
  }

  @override
  bool shouldRepaint(VignettePainter old) =>
      old.turn != turn || old.scene != scene;
}
