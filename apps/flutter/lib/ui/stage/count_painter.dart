import 'dart:math' as math;
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../../domain/growth.dart';
import 'look.dart';

class CountPainter extends CustomPainter {
  const CountPainter({
    required this.growth,
    required this.count,
    required this.kept,
    required this.veil,
    required this.look,
  });
  final Growth growth;
  final double count, kept, veil;
  final StageLook look;

  static const fits = 2600.0, single = 12000;
  static final Float32List _places = _scatter();

  static Float32List _scatter() {
    final golden = (math.sqrt(5) - 1) / 2;
    final places = Float32List(single * 2);
    for (var i = 0; i < single; i++) {
      final far = math.sqrt(i + .5);
      final turn = (i * golden) % 1 * math.pi / 2;
      places[i * 2] = far * math.cos(turn);
      places[i * 2 + 1] = -far * math.sin(turn);
    }
    return places;
  }

  @override
  void paint(Canvas canvas, Size size) {
    if (count < .5 || size.isEmpty) return;
    final whole = math.min(size.width, size.height);
    final reach = whole * crowdReach(count, fits);
    canvas
      ..save()
      ..translate(0, size.height);
    final lost = 1 - kept;
    if (lost > .001) _crowd(canvas, reach, .16, 1);
    _crowd(canvas, reach, 1, kept);
    canvas.restore();
  }

  void _crowd(Canvas canvas, double reach, double strength, double part) {
    if (part <= 0) return;
    final color = Color.lerp(look.first, look.ink, .25)!;
    final ends = growth.bands(count);
    final crowded = (count / fits).clamp(0.0, 1.0);
    final far = count <= single
        ? 0.0
        : (math.log(count / single) / math.log(4)).clamp(0.0, 1.0);
    final shade = strength * (1 - veil * .82);
    double lit(int band) {
      final age = ends.length - 1 - band;
      return (1 - crowded * .52 * math.exp(-age * .5)) * shade;
    }

    if (far > 0) {
      final close = (math.log(count / single) / math.log(300)).clamp(0.0, 1.0);
      final tone = (.34 + .5 * close) * far;
      canvas.save();
      if (part < 1) {
        final edge = reach * math.sqrt(part);
        canvas.clipPath(
          Path()..addOval(Rect.fromCircle(center: Offset.zero, radius: edge)),
        );
      }
      var inner = 0.0;
      for (final (band, end) in ends.indexed) {
        final outer = reach * math.sqrt(end / count);
        if (outer < 1) continue;
        final middle = (inner + outer) / 2;
        canvas.drawArc(
          Rect.fromCircle(center: Offset.zero, radius: middle),
          -math.pi / 2,
          math.pi / 2,
          false,
          Paint()
            ..style = PaintingStyle.stroke
            ..strokeWidth = outer - inner
            ..color = color.withValues(alpha: tone * lit(band)),
        );
        inner = outer;
      }
      canvas.restore();
    }
    if (far >= 1) return;
    final scale = reach / math.sqrt(math.max(1, count));
    final wide = math.max(.9, math.min(11, scale * .55));
    final paint = Paint()
      ..strokeCap = StrokeCap.round
      ..strokeWidth = wide / scale;
    final shown = math.min(single, (count * part).round());
    canvas
      ..save()
      ..scale(scale);
    var from = 0;
    for (final (band, end) in ends.indexed) {
      final until = math.min(shown, end.round());
      if (until <= from) continue;
      canvas.drawRawPoints(
        ui.PointMode.points,
        Float32List.sublistView(_places, from * 2, until * 2),
        paint..color = color.withValues(alpha: lit(band) * (1 - far)),
      );
      from = until;
    }
    canvas.restore();
  }

  @override
  bool shouldRepaint(CountPainter old) =>
      old.count != count ||
      old.kept != kept ||
      old.veil != veil ||
      old.look != look;
}
