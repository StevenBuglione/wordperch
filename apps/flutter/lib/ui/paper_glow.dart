import 'dart:ui' as ui;

import 'package:flutter/widgets.dart';

import 'cover_tint.dart';

class PaperGlow extends StatelessWidget {
  const PaperGlow(this.colors, {super.key});
  final CoverTint colors;

  @override
  Widget build(BuildContext context) =>
      CustomPaint(size: Size.infinite, painter: _GlowPainter(colors));
}

class _GlowPainter extends CustomPainter {
  const _GlowPainter(this.colors);
  final CoverTint colors;

  @override
  void paint(Canvas canvas, Size size) {
    void pool(Color color, Offset at, double reach, double strength) {
      final soft = HSLColor.fromColor(color);
      final tint = soft
          .withLightness(.66)
          .withSaturation((soft.saturation * 1.05).clamp(0.0, .8))
          .toColor();
      canvas.drawRect(
        Offset.zero & size,
        Paint()
          ..shader = ui.Gradient.radial(
            Offset(at.dx * size.width, at.dy * size.height),
            reach * size.width,
            [
              tint.withValues(alpha: strength),
              tint.withValues(alpha: strength * .62),
              tint.withValues(alpha: strength * .2),
              tint.withValues(alpha: 0),
            ],
            const [0, .34, .7, 1],
          ),
      );
    }

    pool(colors.start, const Offset(.98, .10), 1.28, .58);
    pool(colors.end, const Offset(-.04, .26), 1.12, .56);
  }

  @override
  bool shouldRepaint(_GlowPainter old) =>
      old.colors.start != colors.start || old.colors.end != colors.end;
}
