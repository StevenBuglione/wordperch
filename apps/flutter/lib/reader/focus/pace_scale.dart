import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../domain/focus_pace.dart';
import '../../kit.dart';

class PaceScale extends StatelessWidget {
  const PaceScale({
    required this.grade,
    required this.range,
    required this.value,
    required this.dragging,
    required this.preview,
    required this.commit,
    required this.release,
    super.key,
  });
  final PaceGrade grade;
  final FocusPace range;
  final int value;
  final bool dragging;
  final ValueChanged<int?> preview;
  final ValueChanged<int> commit;
  final VoidCallback release;

  @override
  Widget build(BuildContext context) {
    final scaler = MediaQuery.textScalerOf(context);
    final height = math.max(46.0, 30 + scaler.scale(12) * 1.26);
    final edge = math.max(24.0, scaler.scale(12) * 1.65);
    final limit = range.ceiling(grade);
    final rtl = Directionality.of(context) == TextDirection.rtl;
    return LayoutBuilder(
      builder: (context, box) {
        final span = math.max(1.0, box.maxWidth - 2 * edge);
        int at(Offset position) {
          final x = rtl ? box.maxWidth - position.dx : position.dx;
          return range.at(grade, (x - edge) / span);
        }

        return Listener(
          onPointerCancel: (_) => preview(null),
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            excludeFromSemantics: true,
            onTapUp: (e) => commit(at(e.localPosition)),
            onHorizontalDragStart: (e) => preview(at(e.localPosition)),
            onHorizontalDragUpdate: (e) => preview(at(e.localPosition)),
            onHorizontalDragEnd: (_) => release(),
            onHorizontalDragCancel: () => preview(null),
            child: TweenAnimationBuilder<double>(
              duration: dragging ? Duration.zero : motion(context, 165),
              curve: curve,
              tween: Tween(end: (value - grade.low) / (limit - grade.low)),
              builder: (c, fraction, _) => CustomPaint(
                size: Size(box.maxWidth, height),
                painter: _ScaleMarks(
                  grade.low,
                  limit,
                  fraction,
                  edge,
                  Tones.of(c).ink,
                  GlassSurface.selection(c),
                  scaler,
                  rtl,
                ),
              ),
            ),
          ),
        );
      },
    );
  }
}

class _ScaleMarks extends CustomPainter {
  const _ScaleMarks(
    this.low,
    this.high,
    this.fraction,
    this.edge,
    this.ink,
    this.tint,
    this.scaler,
    this.rtl,
  );
  final double fraction, edge;
  final int low, high;
  final Color ink, tint;
  final TextScaler scaler;
  final bool rtl;

  @override
  void paint(Canvas canvas, Size size) {
    final span = math.max(1.0, size.width - edge * 2);
    double position(double f) => edge + span * (rtl ? 1 - f : f);
    final pen = Paint()..strokeCap = StrokeCap.round;
    final spacing = span * 50 / (high - low);
    final labelGap = scaler.scale(12) * 3.4;
    final stride = spacing >= labelGap
        ? 50
        : spacing * 2 >= labelGap
        ? 100
        : 200;
    for (int mark = low; mark <= high; mark += FocusPace.step) {
      final x = position((mark - low) / (high - low));
      final major = mark % 50 == 0;
      pen
        ..strokeWidth = major ? 1.65 : 1.1
        ..color = ink.withValues(alpha: major ? .77 : .37);
      canvas.drawLine(Offset(x, major ? 5 : 11), Offset(x, 21), pen);
      if (mark == low ||
          mark == high ||
          (mark % stride == 0 &&
              (mark - low) * spacing / 50 >= labelGap &&
              (high - mark) * spacing / 50 >= labelGap)) {
        final label = TextPainter(
          text: TextSpan(
            text: '$mark',
            style: type(
              12,
              weight: FontWeight.w500,
              color: ink.withValues(alpha: .8),
            ),
          ),
          textScaler: scaler,
          textDirection: TextDirection.ltr,
        )..layout();
        label.paint(canvas, Offset(x - label.width / 2, 25));
        label.dispose();
      }
    }
    pen
      ..strokeWidth = 3.5
      ..color = tint;
    final cursor = position(fraction);
    canvas.drawLine(Offset(cursor, 2), Offset(cursor, 22), pen);
  }

  @override
  bool shouldRepaint(_ScaleMarks old) =>
      old.low != low ||
      old.high != high ||
      old.fraction != fraction ||
      old.edge != edge ||
      old.ink != ink ||
      old.tint != tint ||
      old.scaler != scaler ||
      old.rtl != rtl;
}
