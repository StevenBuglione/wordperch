import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter/widgets.dart';

class InkLine extends StatefulWidget {
  const InkLine({required this.level, required this.color, super.key});
  final ValueListenable<double> level;
  final Color color;

  @override
  State<InkLine> createState() => _InkLineState();
}

class _InkTrace extends ChangeNotifier {
  static const samples = 96;
  final heights = List.filled(samples, 0.0);
  double travel = 0, smooth = 0, carry = 0;

  void advance(double seconds, double level) {
    smooth += (level.clamp(0.0, 1.0) - smooth) * math.min(1, seconds * 14);
    carry += seconds * 34;
    travel += seconds * 34 / samples;
    while (carry >= 1) {
      carry -= 1;
      for (var i = 0; i < samples - 1; i++) {
        heights[i] = heights[i + 1];
      }
      heights[samples - 1] = smooth;
    }
    notifyListeners();
  }

  double at(double along) {
    final place = along * (samples - 1) + carry;
    final low = place.floor().clamp(0, samples - 1);
    final high = math.min(low + 1, samples - 1);
    return ui.lerpDouble(heights[low], heights[high], place - place.floor())!;
  }
}

class _InkLineState extends State<InkLine> with SingleTickerProviderStateMixin {
  final trace = _InkTrace();
  Duration last = Duration.zero;
  late final Ticker ticker = createTicker((now) {
    final seconds = (now - last).inMicroseconds / 1e6;
    last = now;
    trace.advance(seconds.clamp(0.0, .05), widget.level.value);
  });

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final still = MediaQuery.disableAnimationsOf(context);
    if (still && ticker.isActive) ticker.stop();
    if (!still && !ticker.isActive) {
      last = Duration.zero;
      ticker.start();
    }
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
      painter: _InkPainter(trace, widget.color),
    ),
  );
}

class _InkPainter extends CustomPainter {
  _InkPainter(this.trace, this.color) : super(repaint: trace);
  final _InkTrace trace;
  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    final middle = size.height * .54;
    final reach = size.height * .36;
    const spacing = 13.0;
    final path = Path();
    final steps = (size.width / 1.6).ceil();
    for (var i = 0; i <= steps; i++) {
      final along = i / steps;
      final voice = trace.at(along);
      final phase =
          (along * size.width + trace.travel * size.width) / spacing * math.pi;
      final sway = .62 + .38 * math.sin(phase * .23 + 1.3);
      final height = reach * voice * sway;
      final x =
          along * size.width + math.sin(phase) * 7.4 * math.min(1, voice * 2);
      final y = middle - math.cos(phase) * height - height * .18;
      if (i == 0) {
        path.moveTo(x, y);
      } else {
        path.lineTo(x, y);
      }
    }
    canvas.drawPath(
      path,
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = 1.9
        ..strokeCap = StrokeCap.round
        ..strokeJoin = StrokeJoin.round
        ..shader = ui.Gradient.linear(
          Offset.zero,
          Offset(size.width, 0),
          [color.withValues(alpha: 0), color.withValues(alpha: .55), color],
          const [0, .3, 1],
        ),
    );
  }

  @override
  bool shouldRepaint(_InkPainter old) =>
      old.color != color || old.trace != trace;
}
