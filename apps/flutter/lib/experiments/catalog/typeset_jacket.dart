import 'dart:math';

import 'package:collection/collection.dart';
import 'package:flutter/material.dart';

import '../../studio/sample_books.dart';

class TypesetJacket extends StatelessWidget {
  const TypesetJacket(this.id, this.width, {super.key, this.artOnly = false});
  final int id;
  final double width;
  final bool artOnly;
  @override
  Widget build(BuildContext context) {
    final book = sampleBooks[id];
    final longest = book.title.split(' ').map((w) => w.length).max;
    const paper = Color(0xfffff4db);
    return ExcludeSemantics(
      child: CustomPaint(
        painter: JacketArt(id),
        child: artOnly
            ? null
            : Stack(
                alignment: Alignment.center,
                children: [
                  Positioned(
                    top: width * .11,
                    width: width * .88,
                    child: Text(
                      book.title,
                      textAlign: TextAlign.center,
                      textScaler: TextScaler.noScaling,
                      style: TextStyle(
                        fontFamily: 'Newsreader',
                        height: 1.03,
                        fontSize: width * min(.16, 1.32 / longest),
                        fontWeight: FontWeight.w500,
                        color: paper,
                      ),
                    ),
                  ),
                  Positioned(
                    bottom: width * .095,
                    width: width * .93,
                    child: FittedBox(
                      fit: BoxFit.scaleDown,
                      child: Text(
                        book.author.toUpperCase(),
                        textScaler: TextScaler.noScaling,
                        style: TextStyle(
                          fontSize: width * .078,
                          letterSpacing: width * .014,
                          fontWeight: FontWeight.w600,
                          color: paper,
                        ),
                      ),
                    ),
                  ),
                ],
              ),
      ),
    );
  }
}

const _palette = [
  (0xff482018, 0xffff9957),
  (0xff07354c, 0xff60cfc2),
  (0xff122f2c, 0xffaec370),
  (0xff251f47, 0xff9889f0),
  (0xff173d61, 0xff89c6ed),
  (0xff58263a, 0xffe7948b),
  (0xff4c3421, 0xffe4ba74),
  (0xff262b35, 0xff94b4cc),
];
const _cream = Color(0xffffe7ae);

class JacketArt extends CustomPainter {
  JacketArt(this.id);
  final int id;
  int get i => id - fixtureBooks.length;
  double get shift => i % 6 / 5;
  @override
  bool shouldRepaint(JacketArt old) => id != old.id;
  @override
  void paint(Canvas c, Size s) {
    final book = sampleBooks[id];
    final family = book.series != null
        ? i ~/ 6
        : (i * 3 + i ~/ 8) % _palette.length;
    final (dark, bright) =
        _palette[(family + ((book.volume ?? 1) - 1) * 3) % 8];
    final ink = Color.lerp(Color(dark), const Color(0xff0b1825), shift * .76)!;
    final light = Color.lerp(
      Color(bright),
      const Color(0xffffe6ac),
      shift * .44,
    )!;
    final rect = Offset.zero & s;
    c.drawRect(
      rect,
      Paint()
        ..shader = LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [ink, ink, light, ink],
          stops: const [0, .35, .65, .96],
        ).createShader(rect),
    );
    final w = s.width, h = s.height;
    final p = Paint()..color = ink;
    switch (family) {
      case 0:
        _rail(c, p, w, h);
      case 1:
        p
          ..color = ink.withValues(alpha: .84)
          ..style = PaintingStyle.stroke
          ..strokeWidth = w * .009;
        for (int n = 1; n <= 18; n++) {
          c.drawArc(
            Rect.fromCircle(
              center: Offset(w * (.35 + .34 * shift), h * .4),
              radius: w * n * .045,
            ),
            pi / 15,
            pi * 13 / 15,
            false,
            p,
          );
        }
      case 2:
        p.color = ink.withValues(alpha: .71);
        for (int n = 0; n < 28; n++) {
          final x = n * w / 26, top = h * (.42 + .13 * (1 + sin(8 * n + i)));
          c.drawPath(
            Path()
              ..moveTo(x, top)
              ..lineTo(x - w * .105, .93 * h)
              ..lineTo(x + w * .105, .93 * h)
              ..close(),
            p,
          );
        }
      case 3:
        final center = Offset(w * .5, h * .60);
        c.drawCircle(center, w * .31, Paint()..color = _cream);
        p
          ..style = PaintingStyle.stroke
          ..strokeWidth = w * .006;
        for (int n = 1; n <= 11; n++) {
          c.drawOval(
            Rect.fromCenter(
              center: center,
              width: n * .056 * w,
              height: w * .62,
            ),
            p,
          );
        }
      case 4:
        for (int n = 0; n < 9; n++) {
          c.drawRect(
            Rect.fromLTWH(w * n / 9, .38 * h, .11 * w, .46 * h),
            p
              ..color = (n + i) % 3 == 0
                  ? _cream.withValues(alpha: .30)
                  : ink.withValues(alpha: .62),
          );
        }
      case 6:
        p.color = _cream.withValues(alpha: .64);
        for (int n = 0; n < 22; n++) {
          c.drawRect(
            Rect.fromLTWH(
              (.16 + sin(n * .3 + i) * .1) * w,
              (.45 + n * .014) * h,
              .68 * w,
              .0038 * h,
            ),
            p,
          );
        }
      case 7:
        p.color = _cream;
        for (int n = 0; n < 12; n++) {
          c.drawCircle(
            Offset(w * (.1 + .067 * n), h * (.53 + .12 * sin(n * .8 + i))),
            n % 3 == 0 ? .022 * w : .009 * w,
            p,
          );
        }
      default:
        _ridge(c, w, h, light, ink);
    }
  }

  void _rail(Canvas c, Paint p, double w, double h) {
    final center = Offset((.27 + .46 * shift) * w, (.52 + .06 * shift) * h);
    p.strokeWidth = w * .011;
    for (int n = -3; n < 8; n++) {
      c.drawLine(center, Offset(w * n / 4, .88 * h), p);
    }
    for (int n = 0; n < 7; n++) {
      final t = n / 7;
      c.drawRect(
        Rect.fromLTWH(0, (.56 + t * t * .36) * h, w, .002 * h + t * .009 * h),
        p,
      );
    }
    c.drawCircle(center, w * .05, p..color = _cream);
  }

  void _ridge(Canvas c, double w, double h, Color light, Color ink) {
    final sun = Offset(w * (.27 + .095 * (i % 6)), h * (.49 + .035 * (i % 3)));
    final p = Paint()..color = _cream;
    c.drawCircle(sun, w * .16, p);
    p
      ..color = const Color(0x73ffefc0)
      ..style = PaintingStyle.stroke
      ..strokeWidth = w * .004;
    for (int n = 0; n < 3; n++) {
      c.drawCircle(sun, w * (.185 + n * .025), p);
    }
    p.style = PaintingStyle.fill;
    for (int l = 0; l < 6; l++) {
      final path = Path()..moveTo(0, h);
      for (int n = 0; n <= 40; n++) {
        final x = n / 40,
            y =
                .61 +
                .048 * l +
                sin(7 * x + i + l) * .058 +
                sin(17 * x + i * 3 + l) * .022;
        path.lineTo(x * w, y * h);
      }
      c.drawPath(
        path
          ..lineTo(w, h)
          ..close(),
        p..color = Color.lerp(light, ink, .28 + l * .14)!,
      );
    }
  }
}
