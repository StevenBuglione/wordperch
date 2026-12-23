import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter/widgets.dart';

class LevelBars extends StatefulWidget {
  const LevelBars({required this.level, required this.color, super.key});
  final ValueListenable<double> level;
  final Color color;

  @override
  State<LevelBars> createState() => _LevelBarsState();
}

class _LevelTrace extends ChangeNotifier {
  static const rate = 13.0;
  final heights = List.filled(90, 0.0, growable: true);
  double smooth = 0, carry = 0;

  void advance(double seconds, double level) {
    smooth += (level.clamp(0.0, 1.0) - smooth) * math.min(1, seconds * 20);
    carry += seconds * rate;
    while (carry >= 1) {
      carry -= 1;
      heights
        ..removeAt(0)
        ..add(smooth);
    }
    notifyListeners();
  }
}

class _LevelBarsState extends State<LevelBars>
    with SingleTickerProviderStateMixin {
  final trace = _LevelTrace();
  Duration last = Duration.zero;
  late final Ticker ticker = createTicker((now) {
    final seconds = (now - last).inMicroseconds / 1e6;
    last = now;
    trace.advance(seconds.clamp(0.0, .1), widget.level.value);
  });

  @override
  void initState() {
    super.initState();
    ticker.start().ignore();
  }

  @override
  void dispose() {
    ticker.dispose();
    trace.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => RepaintBoundary(
    child: CustomPaint(
      size: Size.infinite,
      painter: _LevelPainter(
        trace,
        widget.color,
        glides: !MediaQuery.disableAnimationsOf(context),
      ),
    ),
  );
}

class _LevelPainter extends CustomPainter {
  _LevelPainter(this.trace, this.color, {required this.glides})
    : super(repaint: trace);
  final _LevelTrace trace;
  final Color color;
  final bool glides;

  @override
  void paint(Canvas canvas, Size size) {
    const pitch = 5.5, wide = 2.6;
    final middle = size.height / 2;
    final paint = Paint()
      ..strokeWidth = wide
      ..strokeCap = StrokeCap.round;
    final slide = glides ? trace.carry : 0.0;
    for (var i = 0; i < trace.heights.length; i++) {
      final x = size.width - wide - (i + slide) * pitch;
      if (x < wide) break;
      final level = trace.heights[trace.heights.length - 1 - i];
      final tall = level * size.height * .62;
      final fade = math.min(1.0, x / 46);
      final arrive = i == 0 ? slide.clamp(glides ? 0.0 : 1.0, 1.0) : 1.0;
      canvas.drawLine(
        Offset(x, middle - tall / 2),
        Offset(x, middle + tall / 2),
        paint
          ..color = color.withValues(
            alpha: (.42 + level * .58) * fade * arrive * color.a,
          ),
      );
    }
  }

  @override
  bool shouldRepaint(_LevelPainter old) =>
      old.color != color || old.trace != trace || old.glides != glides;
}
