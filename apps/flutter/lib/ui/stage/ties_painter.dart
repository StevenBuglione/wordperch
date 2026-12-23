import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../../domain/ties.dart';
import 'glide.dart';
import 'look.dart';

(String, String, String) tieKey(TieLink link) =>
    link.cause || link.from.compareTo(link.to) < 0
    ? (link.from, link.to, 'link')
    : (link.to, link.from, 'link');

typedef TieRows = ({double top, double tall, Map<String, double> extra});

double tieTop(Glide<Object> glide, TieRows rows, String id) {
  final row = glide.of((id, 'row'));
  var y = rows.top + row * rows.tall;
  for (final MapEntry(key: other, value: extra) in rows.extra.entries) {
    if (other == id) continue;
    y += extra * (row - glide.of((other, 'row'))).clamp(0.0, 1.0);
  }
  return y;
}

class TiesPainter extends CustomPainter {
  TiesPainter({
    required this.links,
    required this.glide,
    required this.look,
    required this.rows,
  }) : super(repaint: glide.clock);
  final List<TieLink> links;
  final Glide<Object> glide;
  final StageLook look;
  final TieRows rows;
  static const gutter = 86.0, _join = 72.0;

  double _y(String id) => tieTop(glide, rows, id) + 18;

  @override
  void paint(Canvas canvas, Size size) {
    final ends = <String>{};
    final sorted = [...links]
      ..sort(
        (a, b) => glide
            .of((tieKey(a), 'near'))
            .compareTo(glide.of((tieKey(b), 'near'))),
      );
    for (final link in sorted) {
      final grown = glide.of(tieKey(link));
      if (grown <= .01) continue;
      final near = glide.of((tieKey(link), 'near'));
      final on = math.min(
        glide.of((link.from, 'on')),
        glide.of((link.to, 'on')),
      );
      ends
        ..add(link.from)
        ..add(link.to);
      _arc(canvas, link, grown, near, on);
    }
    for (final id in ends) {
      final at = Offset(_join, _y(id));
      final on = glide.of((id, 'on')).clamp(0.0, 1.0);
      final big = glide.of((id, 'big'));
      canvas
        ..drawCircle(at, 7, Paint()..color = look.canvas)
        ..drawCircle(
          at,
          4 + big,
          Paint()
            ..color = Color.lerp(
              look.ink,
              look.first,
              big,
            )!.withValues(alpha: on),
        );
    }
  }

  void _arc(Canvas canvas, TieLink link, double grown, double near, double on) {
    final from = _y(link.from), to = _y(link.to);
    final far = (to - from).abs();
    if (far < 2) return;
    final away = far / math.max(1, rows.tall);
    final bulge = (14 + 13 * away).clamp(14.0, 48.0);
    final turn = math.min(bulge, far / 2);
    final way = to > from ? 1.0 : -1.0;
    final left = _join - bulge;
    final path = Path()
      ..moveTo(_join, from)
      ..cubicTo(
        _join - bulge * .6,
        from,
        left,
        from + way * turn * .4,
        left,
        from + way * turn,
      )
      ..lineTo(left, to - way * turn)
      ..cubicTo(left, to - way * turn * .4, _join - bulge * .6, to, _join, to);
    final metric = path.computeMetrics().first;
    final color = Color.lerp(look.quiet, look.first, near)!;
    final line = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = StageLook.stroke + near * .75
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round
      ..color = color.withValues(alpha: on * (.26 + .74 * near));
    final end = (metric.length - (link.cause ? 9 : 0)) * grown;
    if (link.imagined) {
      for (var at = 0.0; at < end; at += 9) {
        canvas.drawPath(metric.extractPath(at, math.min(at + 4, end)), line);
      }
    } else {
      canvas.drawPath(metric.extractPath(0, end), line);
    }
    final tip = metric.getTangentForOffset(end);
    if (!link.cause || tip == null || grown < .5) return;
    final aim = math.atan2(tip.vector.dy, tip.vector.dx);
    canvas.drawPoints(ui.PointMode.polygon, [
      tip.position + Offset.fromDirection(aim + math.pi * .8, 8),
      tip.position,
      tip.position + Offset.fromDirection(aim - math.pi * .8, 8),
    ], line);
  }

  @override
  bool shouldRepaint(TiesPainter old) => true;
}
