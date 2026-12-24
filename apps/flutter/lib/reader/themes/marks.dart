import 'dart:math' as math;

import 'package:flutter/widgets.dart';

import '../../domain/page_theme.dart';

class SunMark extends StatelessWidget {
  const SunMark(this.size, this.color, {this.full = true, super.key});
  final double size;
  final Color color;
  final bool full;

  @override
  Widget build(BuildContext context) => SizedBox.square(
    dimension: size,
    child: CustomPaint(painter: _Sun(color, full)),
  );
}

class _Sun extends CustomPainter {
  const _Sun(this.color, this.full);
  final Color color;
  final bool full;

  @override
  void paint(Canvas canvas, Size size) {
    final middle = size.center(Offset.zero), unit = size.shortestSide / 24;
    final ray = Paint()
      ..color = color
      ..strokeCap = StrokeCap.round
      ..strokeWidth = 2 * unit;
    canvas.drawCircle(middle, 4.6 * unit, Paint()..color = color);
    for (var i = 0; i < 8; i++) {
      final way = Offset.fromDirection(i * math.pi / 4);
      canvas.drawLine(
        middle + way * 7.8 * unit,
        middle + way * (full ? 10.6 : 8) * unit,
        ray,
      );
    }
  }

  @override
  bool shouldRepaint(_Sun old) => old.color != color || old.full != full;
}

class ShadeMark extends StatelessWidget {
  const ShadeMark(this.shade, this.size, this.color, {super.key});
  final PageShade shade;
  final double size;
  final Color color;

  @override
  Widget build(BuildContext context) => shade == PageShade.light
      ? SunMark(size, color)
      : SizedBox.square(
          dimension: size,
          child: CustomPaint(
            painter: shade == PageShade.dark ? _Moon(color) : _Half(color),
          ),
        );
}

class _Moon extends CustomPainter {
  const _Moon(this.color);
  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    final unit = size.shortestSide / 24, middle = size.center(Offset.zero);
    final moon = Path.combine(
      PathOperation.difference,
      Path()..addOval(Rect.fromCircle(center: middle, radius: 9 * unit)),
      Path()..addOval(
        Rect.fromCircle(
          center: middle + const Offset(5.4, -4.2) * unit,
          radius: 7.8 * unit,
        ),
      ),
    );
    canvas.drawPath(moon, Paint()..color = color);
  }

  @override
  bool shouldRepaint(_Moon old) => old.color != color;
}

class _Half extends CustomPainter {
  const _Half(this.color);
  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    final unit = size.shortestSide / 24, middle = size.center(Offset.zero);
    final disc = Rect.fromCircle(center: middle, radius: 9 * unit);
    canvas
      ..drawCircle(
        middle,
        9 * unit,
        Paint()
          ..color = color
          ..style = PaintingStyle.stroke
          ..strokeWidth = 2 * unit,
      )
      ..drawArc(disc, math.pi / 2, math.pi, true, Paint()..color = color);
  }

  @override
  bool shouldRepaint(_Half old) => old.color != color;
}
