import 'dart:math' as math;

import 'package:flutter/widgets.dart';

import '../voice/live.dart';
import 'motion.dart';

class VoiceMark extends StatelessWidget {
  const VoiceMark(this.motion, this.color, {this.size = 24, super.key});
  final LiveMotion motion;
  final Color color;
  final double size;

  @override
  Widget build(BuildContext context) => RepaintBoundary(
    child: CustomPaint(
      size: Size.square(size),
      painter: _VoicePainter(motion, color),
    ),
  );
}

class _VoicePainter extends CustomPainter {
  _VoicePainter(this.motion, this.color) : super(repaint: motion);
  final LiveMotion motion;
  final Color color;
  static const _rest = [5.0, 11.5, 17.0, 9.0, 5.0];

  double _tall(int i) {
    final phase = motion.phase;
    if (motion.still) {
      return phase == LivePhase.thinking ? 5 : _rest[i];
    }
    return switch (phase) {
      LivePhase.listening || LivePhase.interrupted || LivePhase.speaking =>
        2.6 +
            (_rest[i] * 1.12 - 2.6) *
                (.22 +
                    motion.level *
                        (.95 +
                            .34 * math.sin(motion.time * (9 + i * 2.3) + i))),
      LivePhase.thinking =>
        3 + 5.5 * math.max(0, math.sin(motion.time * 5.2 - i * .85)),
      LivePhase.connecting || LivePhase.reconnecting =>
        3 + 2.5 * math.max(0, math.sin(motion.time * 2.6 - i * .5)),
      LivePhase.muted || LivePhase.ended => 2.6,
    };
  }

  @override
  void paint(Canvas canvas, Size size) {
    canvas.scale(size.width / 24);
    final paint = Paint()
      ..color = color
      ..strokeWidth = 2.3
      ..strokeCap = StrokeCap.round;
    for (var i = 0; i < 5; i++) {
      final x = 4.2 + i * 3.9;
      final tall = _tall(i).clamp(.1, 20.0);
      canvas.drawLine(
        Offset(x, 12 - tall / 2),
        Offset(x, 12 + tall / 2),
        paint,
      );
    }
    if (motion.phase == LivePhase.muted) {
      canvas.drawLine(const Offset(5, 4), const Offset(19, 20), paint);
    }
  }

  @override
  bool shouldRepaint(_VoicePainter old) =>
      old.color != color || old.motion != motion;
}
