import 'dart:ui' as ui;

import 'package:flutter/material.dart';

class PhoneTabGlass extends StatelessWidget {
  const PhoneTabGlass({required this.size, required this.lift, super.key});

  final Size size;
  final double lift;

  @override
  Widget build(BuildContext context) {
    final surface = CustomPaint(
      painter: _LensLight(lift),
      child: const SizedBox.expand(),
    );
    if (lift == 0) return surface;
    return RepaintBoundary(
      child: ClipRRect(
        borderRadius: BorderRadius.circular(size.height / 2),
        child: BackdropFilter(
          filter: _magnify(size, .26 * lift),
          child: surface,
        ),
      ),
    );
  }
}

class _LensLight extends CustomPainter {
  const _LensLight(this.lift);

  final double lift;

  @override
  void paint(Canvas canvas, Size size) {
    final rect = Offset.zero & size;
    final radius = Radius.circular(size.height / 2);
    final rim = RRect.fromRectAndRadius(rect.deflate(.5), radius);
    Color tone(int start, int end) =>
        Color.lerp(Color(start), Color(end), lift)!;
    final paint = Paint()
      ..shader = LinearGradient(
        begin: Alignment.topCenter,
        end: Alignment.bottomCenter,
        colors: [
          tone(0x6b12141b, 0x29ffffff),
          tone(0x87131418, 0x0c030c12),
          tone(0xa00b0f13, 0x39061220),
          tone(0x7e111721, 0x21ffffff),
        ],
        stops: const [0, .13, .87, 1],
      ).createShader(rect);
    canvas.drawRRect(rim, paint);
  }

  @override
  bool shouldRepaint(_LensLight old) => lift != old.lift;
}

ui.ImageFilter _magnify(Size size, double gain) {
  final center = size.center(Offset.zero);
  final matrix = Matrix4.translationValues(
    -center.dx * gain,
    -center.dy * gain,
    0,
  )..scaleByDouble(1 + gain, 1 + gain, 1, 1);
  return ui.ImageFilter.matrix(
    matrix.storage,
    filterQuality: FilterQuality.low,
  );
}

class PhoneTabEdge extends StatelessWidget {
  const PhoneTabEdge({required this.size, required this.lift, super.key});

  final Size size;
  final double lift;

  @override
  Widget build(BuildContext context) {
    return CustomPaint(painter: _LensEdge(lift), size: size);
  }
}

class _LensEdge extends CustomPainter {
  const _LensEdge(this.lift);

  final double lift;

  @override
  void paint(Canvas canvas, Size size) {
    final rect = Offset.zero & size;
    final edge = RRect.fromRectAndRadius(
      rect,
      Radius.circular(size.height / 2),
    );
    final light = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1
      ..shader = ui.Gradient.linear(
        rect.topCenter,
        rect.bottomCenter,
        [
          Colors.white.withValues(alpha: .60 * lift),
          Colors.black.withValues(alpha: .28 * lift),
          Colors.black.withValues(alpha: .31 * lift),
          Colors.white.withValues(alpha: .54 * lift),
        ],
        const [0, .10, .88, 1],
      );
    canvas.drawRRect(edge.deflate(.5), light);
    final sheen = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 2.6
      ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 1.2)
      ..shader = ui.Gradient.sweep(
        rect.center,
        [
          Colors.transparent,
          const Color(0xffb6faff).withValues(alpha: .15 * lift),
          const Color(0xffe0a1ff).withValues(alpha: .26 * lift),
          Colors.transparent,
          const Color(0xff77e8ff).withValues(alpha: .27 * lift),
          Colors.transparent,
          const Color(0xffa3cbff).withValues(alpha: .21 * lift),
          const Color(0xff9bffca).withValues(alpha: .20 * lift),
          Colors.transparent,
          const Color(0xffffdca5).withValues(alpha: .21 * lift),
          Colors.transparent,
        ],
        const [0, .11, .185, .25, .34, .49, .64, .71, .76, .82, 1],
      );
    canvas.drawRRect(edge.deflate(2.3), sheen);
  }

  @override
  bool shouldRepaint(_LensEdge old) => lift != old.lift;
}
