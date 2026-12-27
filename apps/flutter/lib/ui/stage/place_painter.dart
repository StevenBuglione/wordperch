import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import 'glide.dart';
import 'look.dart';
import 'mesh.dart';
import 'place_chart.dart';

class WaterPainter extends CustomPainter {
  WaterPainter({
    required this.waters,
    required this.spots,
    required this.glide,
    required this.drift,
    required this.look,
  }) : super(repaint: Listenable.merge([glide.clock, drift]));
  final List<PlaceWater> waters;
  final List<PlaceSpot> spots;
  final Glide<Object> glide;
  final Animation<double> drift;
  final StageLook look;

  @override
  void paint(Canvas canvas, Size size) {
    final chart = PlaceChart.at(size, spots, glide);
    final water = glide.of('water'), rise = glide.of('rise');
    if (water <= .01) return;
    final tone = look.paper ? look.second : look.glowSecond;
    for (final own in waters) {
      final wide = own.width / 2 * chart.scale * (1 + rise * .75);
      final shape = WaterShape(chart, own, wide * (.6 + .4 * water));
      if (shape.empty) continue;
      final near = shape.bank(left: true), far = shape.bank(left: false);
      final mesh = StageMesh();
      final deep = tone.withValues(alpha: (look.paper ? .20 : .34) * water);
      final faint = tone.withValues(alpha: (look.paper ? .12 : .16) * water);
      List<Color> shade(List<Offset> bank) => [
        for (final at in bank)
          Color.lerp(
            deep,
            faint,
            ((at.dx / size.width + at.dy / size.height) / 2).clamp(0.0, 1.0),
          )!,
      ];
      mesh.sheet(near, far, shade(near), shade(far));
      for (final (i, inside) in const [0.0, 6.0, 14.0, 25.0, 39.0].indexed) {
        if (inside > wide * .86) break;
        final color = tone.withValues(
          alpha: const [.95, .56, .40, .27, .16][i] * water,
        );
        for (final left in const [true, false]) {
          final bank = i == 0
              ? (left ? near : far)
              : shape.bank(
                  left: left,
                  inside: inside,
                  phase: drift.value * math.pi * 2,
                );
          mesh.ribbon(
            bank,
            List.filled(bank.length, color),
            i == 0 ? 2.4 : 1.5,
          );
        }
      }
      mesh.draw(canvas);
    }
  }

  @override
  bool shouldRepaint(WaterPainter old) => true;
}

class PlacePainter extends CustomPainter {
  PlacePainter({
    required this.ways,
    required this.spots,
    required this.people,
    required this.glide,
    required this.look,
    required this.scaler,
  }) : super(repaint: glide.clock);
  final List<PlaceWay> ways;
  final List<PlaceSpot> spots;
  final List<PlacePerson> people;
  final Glide<Object> glide;
  final StageLook look;
  final TextScaler scaler;

  static const calm = 22.0, lesser = .92;

  @override
  void paint(Canvas canvas, Size size) {
    final chart = PlaceChart.at(size, spots, glide);
    for (final way in ways) {
      _way(canvas, chart, way);
    }
    for (final spot in spots) {
      _spot(canvas, chart, spot);
    }
  }

  void _way(Canvas canvas, PlaceChart chart, PlaceWay way) {
    final there = glide.of((way.id, 'there'));
    final bright = glide.of((way.id, 'bright'), 1);
    final ghost = glide.of((way.id, 'ghost'));
    final path = chart.curve(way.path);
    for (final metric in path.computeMetrics()) {
      if (ghost > .01) {
        final dash = Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 3
          ..strokeCap = StrokeCap.round
          ..color = look.first.withValues(alpha: .9 * ghost * bright);
        for (var at = 0.0; at < metric.length * ghost; at += 13) {
          canvas.drawPath(
            metric.extractPath(at, math.min(at + 5, metric.length)),
            dash,
          );
        }
      }
      if (there <= .01) continue;
      final half = metric.length / 2 * there;
      final shown = there > .999
          ? path
          : (metric.extractPath(0, half)..addPath(
              metric.extractPath(metric.length - half, metric.length),
              Offset.zero,
            ));
      final alpha = math.min(1, there * 3) * bright;
      Paint line(double wide, double strength) => Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = wide
        ..strokeCap = StrokeCap.round
        ..strokeJoin = StrokeJoin.round
        ..color = look.first.withValues(alpha: strength * alpha);
      if (!look.paper) {
        canvas.drawPath(
          shown,
          line(11, .34)
            ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 8),
        );
      }
      canvas.drawPath(shown, line(3.4, 1));
    }
  }

  void _spot(Canvas canvas, PlaceChart chart, PlaceSpot spot) {
    final seen = glide.of((spot.id, 'seen'));
    if (seen <= .01) return;
    final on = glide.of((spot.id, 'on'));
    final at = chart.on(spot.at);
    final near = ((on - .5) * 2).clamp(0.0, 1.0);
    final alpha =
        seen * (on < .5 ? .66 + on * .68 : 1) * chart.seen(at.dy - 12, 24);
    if (alpha <= .01) return;
    if (near > .01) {
      final wide = 74.0 * (.7 + .3 * near);
      canvas.drawCircle(
        at,
        wide,
        Paint()
          ..shader = ui.Gradient.radial(
            at,
            wide,
            [
              look.glowFirst.withValues(alpha: (look.paper ? .5 : .62) * near),
              look.glowFirst.withValues(alpha: .24 * near),
              look.glowFirst.withValues(alpha: .06 * near),
              look.glowFirst.withValues(alpha: 0),
            ],
            const [0, .3, .64, 1],
          ),
      );
    }
    canvas
      ..drawCircle(
        at,
        6 + 2 * near,
        Paint()..color = look.canvas.withValues(alpha: alpha),
      )
      ..drawCircle(
        at,
        4.5 + 2 * near,
        Paint()
          ..color = Color.lerp(
            look.ink,
            look.first,
            near,
          )!.withValues(alpha: alpha),
      );
    final here = [
      for (final person in people)
        if (person.at == spot.id) person,
    ];
    final size = on < .5 ? 18 + on * 8 : calm + near * 10;
    final name = _name(
      chart,
      spot.name,
      size,
      look.ink.withValues(alpha: alpha),
      at,
      spot.left,
    );
    var y = at.dy + name.height / 2 + 1;
    _write(canvas, chart, name, at, spot.left, at.dy - name.height / 2);
    for (final person in here) {
      final own = glide.of((person.id, 'seen'));
      if (own <= .01) continue;
      final set = _name(
        chart,
        person.name,
        size * lesser,
        look.first.withValues(alpha: own),
        at,
        spot.left,
      );
      final top = y;
      y += set.height;
      _write(canvas, chart, set, at, spot.left, top);
    }
  }

  TextPainter _name(
    PlaceChart chart,
    String words,
    double size,
    Color color,
    Offset at,
    bool left,
  ) {
    TextPainter set(double size) => TextPainter(
      text: TextSpan(text: words, style: look.title(color, size)),
      textDirection: TextDirection.ltr,
      textScaler: scaler,
      maxLines: 1,
    )..layout();
    final name = set(size);
    final room = (left ? at.dx : chart.size.width - at.dx) - 18 - 14;
    if (name.width <= room || room < 60) return name;
    final fit = size * room / name.width;
    name.dispose();
    return set(math.max(14, fit));
  }

  void _write(
    Canvas canvas,
    PlaceChart chart,
    TextPainter name,
    Offset at,
    bool left,
    double y,
  ) {
    final seen = chart.seen(y, name.height);
    if (seen > .01) {
      final x = left ? at.dx - 18 - name.width : at.dx + 18;
      final box = Offset(x, y) & name.size;
      if (seen < 1) {
        canvas.saveLayer(
          box.inflate(4),
          Paint()..color = Color.fromRGBO(0, 0, 0, seen),
        );
      }
      name.paint(canvas, box.topLeft);
      if (seen < 1) canvas.restore();
    }
    name.dispose();
  }

  @override
  bool shouldRepaint(PlacePainter old) => true;
}
