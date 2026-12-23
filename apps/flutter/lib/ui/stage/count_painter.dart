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
    required this.left,
    required this.veil,
    required this.look,
    required this.turn,
  }) : super(repaint: turn);
  final Growth growth;
  final double count, left, veil;
  final StageLook look;
  final Animation<double> turn;

  static final Float32List _places = _scatter(crowdMost.round() + 1);

  static Float32List _scatter(int many) {
    final golden = math.pi * (3 - math.sqrt(5));
    final places = Float32List(many * 2);
    for (var i = 0; i < many; i++) {
      final far = math.sqrt(i + .5);
      places[i * 2] = far * math.cos(i * golden + .6);
      places[i * 2 + 1] = far * math.sin(i * golden + .6);
    }
    return places;
  }

  @override
  void paint(Canvas canvas, Size size) {
    if (count < .02 || size.isEmpty) return;
    final whole = math.min(size.width - 20, size.height) / 2;
    final fewer = left < count * .999;
    final gone = fewer
        ? (math.log(count / math.max(.5, left)) / 2).clamp(0.0, 1.0)
        : 0.0;
    canvas
      ..save()
      ..translate(size.width / 2, size.height / 2)
      ..rotate(turn.value * math.pi * 2);
    _glow(canvas, whole * crowdReach(count), 1 - gone * .7);
    _crowd(canvas, count, whole, 1 - gone * .80);
    if (fewer && left >= .5) {
      _glow(canvas, whole * crowdReach(left), gone);
      _crowd(canvas, left, whole, gone);
    }
    canvas.restore();
  }

  void _glow(Canvas canvas, double reach, double strength) {
    final wide = reach * 1.35 + 24;
    canvas.drawCircle(
      Offset.zero,
      wide,
      Paint()
        ..shader = ui.Gradient.radial(Offset.zero, wide, [
          look.glowSecond.withValues(
            alpha: (look.paper ? .16 : .30) * strength * (1 - veil * .7),
          ),
          look.glowSecond.withValues(alpha: 0),
        ]),
    );
  }

  void _crowd(Canvas canvas, double many, double whole, double strength) {
    final reach = whole * crowdReach(many);
    final (:unit, :next) = crowdScale(many);
    final shade = strength * (1 - veil * .8);
    if (next < 1) _points(canvas, many, reach, unit, shade * (1 - next));
    if (next > 0) _points(canvas, many, reach, unit * 10, shade * next);
  }

  void _points(
    Canvas canvas,
    double many,
    double reach,
    double unit,
    double strength,
  ) {
    final ends = growth.bands(many);
    final few = unit == 1 && many < 400;
    final shown = math.min(
      crowdMost.round(),
      few ? (many + .001).floor() : (many / unit).round(),
    );
    final coming = few ? (many - shown).clamp(0.0, 1.0) : 0.0;
    if (shown == 0 && coming < .02) return;
    final scale = reach / math.sqrt(math.max(1, many / unit));
    final wide = (scale * 1.12).clamp(1.3, 30.0);
    final paint = Paint()
      ..strokeCap = StrokeCap.round
      ..strokeWidth = wide / scale;
    canvas
      ..save()
      ..scale(scale);
    if (shown < 40) {
      var x = 0.0, y = 0.0;
      final all = shown + coming;
      for (var i = 0; i <= shown; i++) {
        final part = (i < shown ? 1 : coming) / all;
        x += _places[i * 2] * part;
        y += _places[i * 2 + 1] * part;
      }
      canvas.translate(-x, -y);
    }
    final young = look.paper ? look.second : look.glowSecond;
    if (coming > .02) {
      canvas.drawCircle(
        Offset(_places[shown * 2], _places[shown * 2 + 1]),
        wide / scale / 2 * coming,
        Paint()..color = young.withValues(alpha: strength),
      );
    }
    var from = 0;
    for (final (band, end) in ends.indexed) {
      final until = band == ends.length - 1
          ? shown
          : math.min(shown, (end / unit).round());
      if (until <= from) continue;
      final age = ends.length - 1 - band;
      final old = 1 - math.exp(-age * .62);
      canvas.drawRawPoints(
        ui.PointMode.points,
        Float32List.sublistView(_places, from * 2, until * 2),
        paint
          ..color = Color.lerp(
            ends.length == 1 ? look.first : young,
            look.first,
            old,
          )!.withValues(alpha: strength),
      );
      from = until;
    }
    canvas.restore();
  }

  @override
  bool shouldRepaint(CountPainter old) =>
      old.count != count ||
      old.left != left ||
      old.veil != veil ||
      old.look != look;
}
