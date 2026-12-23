import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../../domain/ties_layout.dart';
import 'anchors.dart';
import 'glide.dart';
import 'look.dart';
import 'ties.dart';

class TiesScene {
  TiesScene({
    required this.nodes,
    required this.links,
    required this.glide,
    required this.look,
    required this.size,
    required this.scaler,
    required this.ring,
    required this.top,
    this.carried,
  }) {
    for (final node in nodes) {
      _frames[node.id] = _measure(node);
    }
  }
  final List<TieNode> nodes;
  final List<TieLink> links;
  final Glide<Object> glide;
  final StageLook look;
  final Size size;
  final TextScaler scaler;
  final bool ring;
  final double top;
  final String? carried;
  final _frames = <String, Rect>{};
  final painters = <String, (TextPainter, TextPainter?)>{};

  Offset get middle => Offset(size.width / 2, top + (size.height - top) * .48);
  double get rx => size.width * (ring ? .33 : .36);
  double get ry => (size.height - top) * (ring ? .37 : .335);

  Offset spot(String id) =>
      middle +
      Offset(
        (glide.of((id, 'x')) - glide.of('x')) * rx,
        (glide.of((id, 'y')) - glide.of('y')) * ry,
      );

  Rect _measure(TieNode node) {
    final big = glide.of((node.id, 'big'));
    final at = 20 + 14 * big;
    final wide = big > .5 ? size.width * .8 : size.width * .42;
    final name = TextPainter(
      text: TextSpan(text: node.name, style: look.name(null, at)),
      textAlign: TextAlign.center,
      textDirection: TextDirection.ltr,
      textScaler: scaler,
      maxLines: 2,
      ellipsis: '…',
    )..layout(maxWidth: wide);
    final detail = node.detail.isEmpty
        ? null
        : (TextPainter(
            text: TextSpan(text: node.detail, style: look.small()),
            textAlign: TextAlign.center,
            textDirection: TextDirection.ltr,
            textScaler: scaler,
            maxLines: 2,
            ellipsis: '…',
          )..layout(maxWidth: wide));
    painters[node.id] = (name, detail);
    final width = math.max(name.width, detail?.width ?? 0);
    final height = name.height + (detail == null ? 0 : detail.height + 3);
    var center = spot(node.id);
    if (glide.of((node.id, 'on')) > .5) {
      final half = width / 2 + 14;
      if (half * 2 < size.width) {
        center = Offset(center.dx.clamp(half, size.width - half), center.dy);
      }
    }
    return Rect.fromCenter(center: center, width: width, height: height);
  }

  Rect? frame(String id) => _frames[id];

  void anchor(StageAnchors anchors) {
    for (final node in nodes) {
      final frame = _frames[node.id]!;
      final name = painters[node.id]!.$1;
      anchors.put(node.id, (
        box: Offset(frame.center.dx - name.width / 2, frame.top) & name.size,
        text: node.name,
        style: look.name(null, 20 + 14 * glide.of((node.id, 'big'))),
        wide: size.width,
      ));
    }
  }
}

class TiesPainter extends CustomPainter {
  TiesPainter(this.s);
  final TiesScene s;

  static double _exit(Rect box, Offset along) {
    final wide = box.width / 2 + 12, high = box.height / 2 + 9;
    final x = along.dx.abs() < .001 ? double.infinity : wide / along.dx.abs();
    final y = along.dy.abs() < .001 ? double.infinity : high / along.dy.abs();
    return math.min(x, y);
  }

  @override
  void paint(Canvas canvas, Size size) {
    for (final link in s.links) {
      _link(canvas, link);
    }
    for (final node in s.nodes) {
      final frame = s.frame(node.id)!;
      final on = s.glide.of((node.id, 'on'));
      if (on < .01 || !frame.overlaps((Offset.zero & size).inflate(40))) {
        continue;
      }
      final (name, detail) = s.painters[node.id]!;
      final named = s.glide.of((node.id, 'named'), 1);
      canvas.saveLayer(
        frame.inflate(8),
        Paint()..color = Colors.white.withValues(alpha: on.clamp(0, 1)),
      );
      if (named < 1) {
        final y = frame.top + name.height - 2;
        canvas.drawLine(
          Offset(frame.center.dx - name.width / 2, y),
          Offset(frame.center.dx + name.width / 2, y),
          Paint()
            ..strokeWidth = StageLook.stroke
            ..strokeCap = StrokeCap.round
            ..color = s.look.quiet.withValues(alpha: 1 - named),
        );
      }
      if (named > 0) {
        if (named < 1) {
          canvas.saveLayer(
            frame.inflate(8),
            Paint()..color = Colors.white.withValues(alpha: named),
          );
        }
        if (s.carried != node.id) {
          name.paint(
            canvas,
            Offset(frame.center.dx - name.width / 2, frame.top),
          );
        }
        detail?.paint(
          canvas,
          Offset(
            frame.center.dx - detail.width / 2,
            frame.top + name.height + 3,
          ),
        );
        if (named < 1) canvas.restore();
      }
      canvas.restore();
    }
    for (final (name, detail) in s.painters.values) {
      name.dispose();
      detail?.dispose();
    }
  }

  void _link(Canvas canvas, TieLink link) {
    final grown = s.glide.of(tieKey(link));
    if (grown <= .01) return;
    final a = s.frame(link.from), b = s.frame(link.to);
    if (a == null || b == null) return;
    final on = math.min(
      s.glide.of((link.from, 'on')),
      s.glide.of((link.to, 'on')),
    );
    final path = Path();
    if (s.ring) {
      double turn(Rect r) => math.atan2(
        (r.center.dy - s.middle.dy) / s.ry,
        (r.center.dx - s.middle.dx) / s.rx,
      );
      var from = turn(a), to = turn(b);
      if (to < from) to += math.pi * 2;
      Offset at(double t) => ringPoint(s.middle, s.rx, s.ry, t);
      while (a.inflate(11).contains(at(from)) && from < to) {
        from += .01;
      }
      while (b.inflate(11).contains(at(to)) && to > from) {
        to -= .01;
      }
      path.addArc(
        Rect.fromCenter(center: s.middle, width: s.rx * 2, height: s.ry * 2),
        from,
        math.max(.02, (to - from) * grown),
      );
    } else {
      final along = b.center - a.center;
      final length = along.distance;
      if (length < 1) return;
      final way = along / length;
      final from = a.center + way * _exit(a, way);
      final to = b.center - way * _exit(b, way);
      if ((to - from).dx * way.dx + (to - from).dy * way.dy < 6) return;
      final end = Offset.lerp(from, to, grown)!;
      path
        ..moveTo(from.dx, from.dy)
        ..lineTo(end.dx, end.dy);
    }
    final metric = path.computeMetrics().firstOrNull;
    if (metric == null) return;
    final line = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = StageLook.stroke
      ..strokeCap = StrokeCap.round
      ..color = (link.imagined ? s.look.quiet : s.look.first).withValues(
        alpha: on,
      );
    final label = link.label.isEmpty
        ? null
        : (TextPainter(
            text: TextSpan(
              text: link.label,
              style: s.look.small(s.look.ink.withValues(alpha: on * grown)),
            ),
            textDirection: TextDirection.ltr,
            textScaler: s.scaler,
          )..layout());
    var hole = (0.0, 0.0);
    final middle = metric.getTangentForOffset(metric.length / 2);
    if (label != null && middle != null) {
      final flat = middle.vector.dx.abs(), steep = middle.vector.dy.abs();
      final half = flat > .001 && label.width / 2 / flat < label.height / steep
          ? label.width / 2 / flat + 7
          : math.min(
                  label.width / 2 / math.max(flat, .01),
                  label.height / 2 / math.max(steep, .01),
                ) +
                7;
      hole = (metric.length / 2 - half, metric.length / 2 + half);
    }
    void stroke(double from, double to) {
      if (to - from < 1) return;
      if (!link.imagined) {
        canvas.drawPath(metric.extractPath(from, to), line);
        return;
      }
      for (var at = from; at < to; at += 9) {
        canvas.drawPath(metric.extractPath(at, math.min(at + 4, to)), line);
      }
    }

    if (label == null || middle == null) {
      stroke(0, metric.length);
    } else {
      stroke(0, math.max(0, hole.$1));
      stroke(math.min(metric.length, hole.$2), metric.length);
      label.paint(
        canvas,
        middle.position - Offset(label.width / 2, label.height / 2),
      );
    }
    label?.dispose();
    final tip = metric.getTangentForOffset(metric.length);
    if (link.cause && tip != null && grown > .6) {
      final way = tip.vector.direction;
      canvas.drawPoints(ui.PointMode.polygon, [
        tip.position + Offset.fromDirection(way + math.pi * .82, 9),
        tip.position,
        tip.position + Offset.fromDirection(way - math.pi * .82, 9),
      ], line..strokeJoin = StrokeJoin.round);
    }
  }

  @override
  bool shouldRepaint(TiesPainter old) => true;
}
