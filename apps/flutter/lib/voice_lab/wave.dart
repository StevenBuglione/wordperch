import 'dart:math';
import 'package:flutter/material.dart';

class VoiceWave extends StatefulWidget {
  const VoiceWave(this.active, this.color, {super.key});
  final bool active;
  final Color color;
  @override
  State<VoiceWave> createState() => _WaveState();
}

class _WaveState extends State<VoiceWave> with SingleTickerProviderStateMixin {
  late final sweep = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 2300),
  );
  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    update();
  }

  @override
  void didUpdateWidget(VoiceWave old) {
    super.didUpdateWidget(old);
    update();
  }

  void update() {
    if (!widget.active || MediaQuery.disableAnimationsOf(context)) {
      sweep.reset();
    } else if (!sweep.isAnimating) {
      sweep.repeat();
    }
  }

  @override
  void dispose() {
    sweep.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => SizedBox(
    height: 54,
    child: CustomPaint(painter: _Bars(sweep, widget.color)),
  );
}

class _Bars extends CustomPainter {
  _Bars(this.sweep, this.color) : super(repaint: sweep);
  final Animation<double> sweep;
  final Color color;
  @override
  void paint(Canvas canvas, Size size) {
    final phase = sweep.value * 2 * pi;
    final n = (size.width / 6).floor().clamp(30, 100);
    final step = size.width / n;
    final brush = Paint()
      ..strokeWidth = step * .5
      ..strokeCap = StrokeCap.round;
    for (int i = 0; i < n; i++) {
      final x = (i + .5) * step, u = (i + .5) / n;
      final envelope = sin(u * pi);
      final height =
          (sin(u * 14 + phase) * .56 +
                  sin(u * 32 - phase) * .32 +
                  sin(u * 52) * .12)
              .abs();
      final half = size.height * .46 * envelope * (.11 + .89 * height);
      brush.color = color.withValues(alpha: .22 + .74 * envelope);
      canvas.drawLine(
        Offset(x, size.height / 2 - half),
        Offset(x, size.height / 2 + half),
        brush,
      );
    }
  }

  @override
  bool shouldRepaint(_Bars old) => old.color != color || old.sweep != sweep;
}
