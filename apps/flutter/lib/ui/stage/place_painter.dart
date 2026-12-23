import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import 'glide.dart';
import 'look.dart';
import 'place.dart';

class PlaceChart {
  PlaceChart(this.size) : scale = math.max(size.width / 100, size.height / 130);
  final Size size;
  final double scale;

  Offset on(Offset at) => Offset(
    size.width / 2 + (at.dx - 50) * scale,
    size.height / 2 + (at.dy - 65) * scale,
  );
}

class PlacePainter extends CustomPainter {
  PlacePainter({
    required this.chart,
    required this.waters,
    required this.ways,
    required this.spots,
    required this.people,
    required this.glide,
    required this.look,
    required this.scaler,
  }) : super(repaint: glide.clock);
  final PlaceChart chart;
  final List<PlaceWater> waters;
  final List<PlaceWay> ways;
  final List<PlaceSpot> spots;
  final List<PlacePerson> people;
  final Glide<Object> glide;
  final StageLook look;
  final TextScaler scaler;
  static const road = 5.0;

  Path _curve(List<Offset> points) {
    final at = points.map(chart.on).toList();
    final path = Path();
    if (at.isEmpty) return path;
    path.moveTo(at.first.dx, at.first.dy);
    for (var i = 0; i + 1 < at.length; i++) {
      final before = at[math.max(0, i - 1)], from = at[i], to = at[i + 1];
      final after = at[math.min(at.length - 1, i + 2)];
      final a = from + (to - before) / 6, b = to - (after - from) / 6;
      path.cubicTo(a.dx, a.dy, b.dx, b.dy, to.dx, to.dy);
    }
    return path;
  }

  Path _body(PlaceWater water, double wide) {
    final own = water.path;
    if (own.length < 2) return Path();
    final path = [
      own.first + (own.first - own[1]) * 3,
      ...own,
      own.last + (own.last - own[own.length - 2]) * 3,
    ];
    final left = <Offset>[], right = <Offset>[];
    for (final metric in _curve(path).computeMetrics()) {
      const steps = 40;
      for (var i = 0; i <= steps; i++) {
        final tangent = metric.getTangentForOffset(metric.length * i / steps);
        if (tangent == null) continue;
        final side = Offset(-tangent.vector.dy, tangent.vector.dx);
        final near = 1 + .1 * math.sin(i * .41),
            far = 1 + .1 * math.cos(i * .3);
        left.add(tangent.position + side * wide * near);
        right.add(tangent.position - side * wide * far);
      }
    }
    return _smooth(left)
      ..extendWithPath(_smooth([...right.reversed]), Offset.zero)
      ..close();
  }

  Path _smooth(List<Offset> at) {
    final path = Path()..moveTo(at.first.dx, at.first.dy);
    for (var i = 1; i + 1 < at.length; i++) {
      final middle = (at[i] + at[i + 1]) / 2;
      path.quadraticBezierTo(at[i].dx, at[i].dy, middle.dx, middle.dy);
    }
    return path..lineTo(at.last.dx, at.last.dy);
  }

  @override
  void paint(Canvas canvas, Size size) {
    final area = Offset.zero & size;
    canvas
      ..saveLayer(area.inflate(2), Paint())
      ..clipRect(area);
    final water = glide.of('water'), rise = glide.of('rise');
    for (final own in waters) {
      final wide = own.width / 2 * chart.scale * (1 + rise * .75);
      final body = _body(own, wide * (.7 + .3 * water));
      canvas
        ..drawPath(
          body,
          Paint()
            ..shader = ui.Gradient.linear(
              Offset(0, size.height * .1),
              Offset(size.width, size.height * .9),
              [
                look.second.withValues(alpha: .3 * water),
                look.second.withValues(alpha: .13 * water),
              ],
            ),
        )
        ..drawPath(
          body,
          Paint()
            ..style = PaintingStyle.stroke
            ..strokeWidth = StageLook.stroke
            ..strokeJoin = StrokeJoin.round
            ..color = look.second.withValues(alpha: .6 * water),
        );
    }
    canvas
      ..drawRect(
        area,
        Paint()
          ..blendMode = BlendMode.dstIn
          ..shader = ui.Gradient.linear(
            area.topCenter,
            area.bottomCenter,
            const [
              Color(0x00000000),
              Color(0xff000000),
              Color(0xff000000),
              Color(0x00000000),
            ],
            const [0, .13, .86, 1],
          ),
      )
      ..restore();
    for (final way in ways) {
      _way(canvas, way);
    }
    for (final spot in spots) {
      _spot(canvas, spot);
    }
    for (final person in people) {
      _person(canvas, person);
    }
  }

  void _way(Canvas canvas, PlaceWay way) {
    final there = glide.of((way.id, 'there'));
    final ghost = glide.of((way.id, 'ghost'));
    for (final metric in _curve(way.path).computeMetrics()) {
      if (ghost > .01) {
        final dash = Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = StageLook.stroke
          ..strokeCap = StrokeCap.round
          ..color = look.ink.withValues(alpha: .62 * ghost);
        for (var at = 0.0; at < metric.length; at += 9) {
          canvas.drawPath(
            metric.extractPath(at, math.min(at + 4, metric.length)),
            dash,
          );
        }
      }
      if (there > .01 || way.state == 'gone') {
        final solid = Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = road
          ..strokeCap = StrokeCap.round
          ..color = look.ink.withValues(
            alpha: math.max(
              math.min(1, there * 3),
              way.state == 'gone' ? .5 : 0,
            ),
          );
        final stub = math.min(12.0, metric.length * .1);
        final half = math.max(
          metric.length / 2 * there,
          way.state == 'gone' ? stub : 0.0,
        );
        canvas
          ..drawPath(metric.extractPath(0, half), solid)
          ..drawPath(
            metric.extractPath(metric.length - half, metric.length),
            solid,
          );
      }
    }
  }

  void _spot(Canvas canvas, PlaceSpot spot) {
    final on = glide.of((spot.id, 'on'));
    if (on <= .01) return;
    final at = chart.on(spot.at);
    canvas.drawCircle(
      at,
      5,
      Paint()..color = look.ink.withValues(alpha: on.clamp(0, 1)),
    );
    final name = TextPainter(
      text: TextSpan(
        text: spot.name,
        style: look.name(look.ink.withValues(alpha: on.clamp(0, 1)), 17),
      ),
      textDirection: TextDirection.ltr,
      textScaler: scaler,
      maxLines: 1,
    )..layout();
    final x = spot.left ? at.dx - 13 - name.width : at.dx + 13;
    name
      ..paint(canvas, Offset(x, at.dy - name.height / 2))
      ..dispose();
  }

  void _person(Canvas canvas, PlacePerson person) {
    final on = glide.of((person.id, 'on'));
    if (on <= .01) return;
    final at = chart.on(
      Offset(glide.of((person.id, 'x')), glide.of((person.id, 'y'))),
    );
    final left =
        spots.where((s) => s.id == person.at).firstOrNull?.left ?? false;
    final name = TextPainter(
      text: TextSpan(
        text: person.name,
        style: look.name(look.first.withValues(alpha: on.clamp(0, 1)), 17),
      ),
      textDirection: TextDirection.ltr,
      textScaler: scaler,
      maxLines: 1,
    )..layout();
    final x = left ? at.dx - 13 - name.width : at.dx + 13;
    name
      ..paint(canvas, Offset(x, at.dy + 13))
      ..dispose();
  }

  @override
  bool shouldRepaint(PlacePainter old) => true;
}
