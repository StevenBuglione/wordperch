import 'dart:math' as math;
import 'dart:ui';

import 'glide.dart';

typedef PlaceWater = ({List<Offset> path, double width});
typedef PlaceWay = ({String id, List<Offset> path, String state});
typedef PlaceSpot = ({String id, String name, Offset at, bool left});
typedef PlacePerson = ({String id, String name, String at});

class PlaceChart {
  const PlaceChart({
    required this.size,
    required this.middle,
    required this.anchor,
    required this.scale,
  });

  factory PlaceChart.at(
    Size size,
    List<PlaceSpot> spots,
    Glide<Object> glide, {
    bool goal = false,
  }) {
    double value(String key, double fallback) =>
        goal ? glide.goal(key, fallback) : glide.of(key, fallback);
    final whole = _whole(spots);
    final far = math.min(
      size.height * .70 / math.max(24, whole.height),
      size.width * .56 / math.max(24, whole.width),
    );
    final near = math.max(far * 1.42, size.shortestSide / 62);
    return PlaceChart(
      size: size,
      middle: Offset(value('x', whole.center.dx), value('y', whole.center.dy)),
      anchor: Offset(value('across', .5), value('down', .5)),
      scale: lerpDouble(far, near, value('near', 0))!,
    );
  }

  static Rect _whole(List<PlaceSpot> spots) => spots.isEmpty
      ? const Rect.fromLTWH(0, 0, 100, 130)
      : spots
            .skip(1)
            .fold(
              spots.first.at & Size.zero,
              (all, spot) => all.expandToInclude(spot.at & Size.zero),
            );

  static bool touches(PlaceWay way, List<PlaceSpot> spots, String? focus) {
    final spot = spots.where((spot) => spot.id == focus).firstOrNull;
    return spot == null || way.path.any((at) => (at - spot.at).distance < 4);
  }

  static Map<Object, double> camera(List<PlaceSpot> spots, String? focus) {
    final spot = spots.where((spot) => spot.id == focus).firstOrNull;
    final middle = spot?.at ?? _whole(spots).center;
    return {
      'x': middle.dx,
      'y': middle.dy,
      'across': spot == null ? .5 : (spot.left ? .78 : .24),
      'down': spot == null ? .5 : .43,
      'near': spot == null ? 0 : 1,
    };
  }

  final Size size;
  final Offset middle, anchor;
  final double scale;

  Offset on(Offset at) =>
      Offset(size.width * anchor.dx, size.height * anchor.dy) +
      (at - middle) * scale;

  double seen(double y, double tall) =>
      (((y + 4) / 26).clamp(0.0, 1.0)) *
      (((size.height + 10 - y - tall) / 26).clamp(0.0, 1.0));

  Path curve(List<Offset> points) {
    final at = points.map(on).toList();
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
}

class WaterShape {
  WaterShape(PlaceChart chart, PlaceWater water, this.wide) {
    final own = water.path;
    if (own.length < 2) return;
    final path = chart.curve([
      own.first + (own.first - own[1]) * 4,
      ...own,
      own.last + (own.last - own[own.length - 2]) * 4,
    ]);
    for (final metric in path.computeMetrics()) {
      for (var i = 0; i <= steps; i++) {
        final tangent = metric.getTangentForOffset(metric.length * i / steps);
        if (tangent == null) continue;
        _spine.add(tangent.position);
        _side.add(Offset(-tangent.vector.dy, tangent.vector.dx));
      }
    }
  }

  static const steps = 56;
  final double wide;
  final _spine = <Offset>[], _side = <Offset>[];
  bool get empty => _spine.length < 3;

  List<Offset> _bank(bool left, double inside, double phase) => [
    for (var i = 0; i < _spine.length; i++)
      _spine[i] +
          _side[i] *
              ((left ? 1 : -1) *
                  (wide *
                          (1 +
                              (left
                                  ? .10 * math.sin(i * .41)
                                  : .10 * math.cos(i * .3))) -
                      inside -
                      (inside == 0
                          ? 0
                          : 1.6 * math.sin(i * .8 + phase + inside * .3)))),
  ];

  Path body() => _smooth(_bank(true, 0, 0))
    ..extendWithPath(_smooth([..._bank(false, 0, 0).reversed]), Offset.zero)
    ..close();

  Path line({required bool left, required double inside, double phase = 0}) =>
      _smooth(_bank(left, inside, phase));

  Path _smooth(List<Offset> at) {
    final path = Path()..moveTo(at.first.dx, at.first.dy);
    for (var i = 1; i + 1 < at.length; i++) {
      final middle = (at[i] + at[i + 1]) / 2;
      path.quadraticBezierTo(at[i].dx, at[i].dy, middle.dx, middle.dy);
    }
    return path..lineTo(at.last.dx, at.last.dy);
  }
}
