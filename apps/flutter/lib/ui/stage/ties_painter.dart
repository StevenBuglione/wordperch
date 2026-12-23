import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import 'look.dart';

typedef TieThread = ({
  Rect from,
  Rect to,
  double grown,
  double alpha,
  bool cause,
  bool imagined,
  bool round,
});

class TiesPainter extends CustomPainter {
  TiesPainter({
    required this.threads,
    required this.look,
    required this.starts,
    required this.rests,
    required this.resting,
  });
  final List<TieThread> threads;
  final StageLook look;
  final double starts, rests, resting;
  static const trunk = StageLook.margin + 10;

  @override
  void paint(Canvas canvas, Size size) {
    final tail = rests - 8;
    if (resting > .01 && tail - starts > 24) {
      canvas.drawLine(
        Offset(trunk, starts),
        Offset(trunk, tail),
        Paint()
          ..strokeWidth = StageLook.stroke
          ..strokeCap = StrokeCap.round
          ..color = look.quiet.withValues(alpha: .30 * resting),
      );
    }
    for (final thread in threads) {
      _thread(canvas, thread);
    }
  }

  Path _path(TieThread thread) {
    final end = Offset(thread.to.left - 13, thread.to.center.dy);
    if (thread.round) {
      final from = Offset(thread.from.left - 13, thread.from.center.dy);
      const out = StageLook.margin - 14;
      return Path()
        ..moveTo(from.dx, from.dy)
        ..cubicTo(out, from.dy, out, from.dy, out, from.dy - 22)
        ..lineTo(out, end.dy + 22)
        ..cubicTo(out, end.dy, out, end.dy, end.dx, end.dy);
    }
    final from = math.max(starts, thread.from.bottom + 12);
    final turn = math.min(24.0, (end.dy - from).abs() / 2);
    return Path()
      ..moveTo(trunk, from)
      ..lineTo(trunk, end.dy - turn)
      ..cubicTo(
        trunk,
        end.dy - turn * .4,
        trunk + (end.dx - trunk) * .3,
        end.dy,
        end.dx,
        end.dy,
      );
  }

  void _thread(Canvas canvas, TieThread thread) {
    if (thread.alpha <= .01 || thread.grown <= .01) return;
    if (!thread.round && thread.to.center.dy - thread.from.bottom < 14) return;
    final metric = _path(thread).computeMetrics().firstOrNull;
    if (metric == null || metric.length < 4) return;
    final end = metric.length * thread.grown;
    final shown = Path();
    if (thread.imagined) {
      for (var at = 0.0; at < end; at += 10) {
        shown.addPath(
          metric.extractPath(at, math.min(at + 4, end)),
          Offset.zero,
        );
      }
    } else {
      shown.addPath(metric.extractPath(0, end), Offset.zero);
    }
    final head = metric.getTangentForOffset(end);
    if (thread.cause && head != null && thread.grown > .6) {
      final aim = math.atan2(head.vector.dy, head.vector.dx);
      final wing = 9 * ((thread.grown - .6) / .4);
      shown
        ..moveTo(
          head.position.dx + math.cos(aim + math.pi * .8) * wing,
          head.position.dy + math.sin(aim + math.pi * .8) * wing,
        )
        ..lineTo(head.position.dx, head.position.dy)
        ..lineTo(
          head.position.dx + math.cos(aim - math.pi * .8) * wing,
          head.position.dy + math.sin(aim - math.pi * .8) * wing,
        );
    }
    final box = shown.getBounds();
    Paint line(double wide, double alpha) => Paint()
      ..style = PaintingStyle.stroke
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round
      ..strokeWidth = wide
      ..shader = ui.Gradient.linear(
        box.topCenter,
        box.bottomCenter.translate(0, 1),
        [
          look.glowSecond.withValues(alpha: alpha * thread.alpha),
          look.first.withValues(alpha: alpha * thread.alpha),
        ],
      );
    if (!look.paper) {
      canvas.drawPath(
        shown,
        line(7, .42)..maskFilter = const MaskFilter.blur(BlurStyle.normal, 7),
      );
    }
    canvas.drawPath(shown, line(2.4, 1));
  }

  @override
  bool shouldRepaint(TiesPainter old) => true;
}
