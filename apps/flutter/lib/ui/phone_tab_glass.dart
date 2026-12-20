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
    final gain = .26 * lift;
    final center = size.center(Offset.zero);
    final matrix = Matrix4.translationValues(
      -center.dx * gain,
      -center.dy * gain,
      0,
    )..scaleByDouble(1 + gain, 1 + gain, 1, 1);
    return RepaintBoundary(
      child: ClipRRect(
        borderRadius: BorderRadius.circular(size.height / 2),
        child: BackdropFilter(
          filter: ui.ImageFilter.matrix(
            matrix.storage,
            filterQuality: FilterQuality.low,
          ),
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
          tone(0x6b12141b, 0x50ffffff),
          tone(0x87131418, 0x0c030c12),
          tone(0xa00b0f13, 0x39061220),
          tone(0x7e111721, 0x48ffffff),
        ],
        stops: const [0, .13, .87, 1],
      ).createShader(rect);
    canvas.drawRRect(rim, paint);
    if (lift == 0) return;
    paint
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1
      ..shader = LinearGradient(
        begin: Alignment.topCenter,
        end: Alignment.bottomCenter,
        colors: [
          Colors.white.withValues(alpha: .76 * lift),
          Colors.black.withValues(alpha: .26 * lift),
          Colors.black.withValues(alpha: .19 * lift),
          Colors.white.withValues(alpha: .7 * lift),
        ],
        stops: const [0, .1, .89, 1],
      ).createShader(rect);
    canvas.drawRRect(rim, paint);
  }

  @override
  bool shouldRepaint(_LensLight old) => lift != old.lift;
}
