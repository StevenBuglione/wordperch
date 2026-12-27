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
    final close = value('near', 0);
    double room(PlaceSpot spot, String side) =>
        goal ? glide.goal((spot.id, side)) : glide.of((spot.id, side));
    var fits = far;
    for (final high in spots) {
      for (final low in spots) {
        final down = low.at.dy - high.at.dy;
        if (down <= 0) continue;
        final free = size.height - room(high, 'above') - room(low, 'below');
        fits = math.min(fits, free / down);
      }
    }
    fits = math.max(fits, far * .5);
    var least = double.negativeInfinity, most = double.infinity;
    for (final spot in spots) {
      final from = (spot.at.dy - whole.center.dy) * fits;
      least = math.max(least, room(spot, 'above') - from);
      most = math.min(most, size.height - room(spot, 'below') - from);
    }
    final half = size.height / 2;
    final centre = least > most
        ? (least + most) / 2
        : math.min(most, math.max(least, half));
    final moved = (centre - half) / math.max(1, size.height);
    return PlaceChart(
      size: size,
      middle: Offset(value('x', whole.center.dx), value('y', whole.center.dy)),
      anchor: Offset(
        value('across', .5),
        value('down', .5) + moved * (1 - close),
      ),
      scale: lerpDouble(fits, near, close)!,
    );
  }

  static const top = 22.0, foot = 16.0;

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
    final path = [
      own.first + (own.first - own[1]) * 2.5,
      ...own,
      own.last + (own.last - own[own.length - 2]) * 2.5,
    ].map(chart.on).toList();
    for (var i = 0; i + 1 < path.length; i++) {
      final before = path[math.max(0, i - 1)], from = path[i], to = path[i + 1];
      final after = path[math.min(path.length - 1, i + 2)];
      final a = from + (to - before) / 6, b = to - (after - from) / 6;
      final last = i + 2 == path.length;
      for (var k = 0; k < bends + (last ? 1 : 0); k++) {
        final t = k / bends, u = 1 - t;
        final along =
            (a - from) * (u * u) + (b - a) * (2 * u * t) + (to - b) * (t * t);
        final far = along.distance;
        if (far < .001) continue;
        _spine.add(
          from * (u * u * u) +
              a * (3 * u * u * t) +
              b * (3 * u * t * t) +
              to * (t * t * t),
        );
        _side.add(Offset(-along.dy, along.dx) / far);
      }
    }
  }

  static const bends = 18;
  final double wide;
  final _spine = <Offset>[], _side = <Offset>[];
  bool get empty => _spine.length < 3;

  List<Offset> bank({required bool left, double inside = 0, double phase = 0}) {
    final way = left ? 1.0 : -1.0;
    return [
      for (var i = 0; i < _spine.length; i++)
        _spine[i] +
            _side[i] *
                way *
                (wide *
                        (1 +
                            .07 *
                                (left
                                    ? math.sin(i * .17)
                                    : math.cos(i * .125))) -
                    inside -
                    (inside == 0
                        ? 0
                        : 1.6 * math.sin(i * .33 + phase + inside * .3))),
    ];
  }
}
