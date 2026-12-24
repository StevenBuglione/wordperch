import 'dart:math' as math;

import 'package:collection/collection.dart';

import 'map_space.dart';

class Body {
  Body(this.center, this.radius, this.name)
    : _halo = radius + 4,
      _name = name.grown(4, 2);
  final Spot center;
  final double radius;
  final Area name;
  final double _halo;
  final Area _name;

  late final Area _wide = name.grown(9, 6);

  bool holds(Spot at) => apart(at, center) < _halo || _name.holds(at);
  bool nears(Spot at) => apart(at, center) < _halo + 5 || _wide.holds(at);

  bool meets(Area area) {
    if (name.meets(area)) return true;
    final x = center.x.clamp(area.left, area.right);
    final y = center.y.clamp(area.top, area.bottom);
    return apart((x: x, y: y), center) < radius + 2;
  }
}

class PathFinder {
  PathFinder(this.bodies, this.width, this.height);
  final List<Body> bodies;
  final double width, height;

  static const _step = 4.0, _cell = 6.0;

  List<Spot> bow(int from, int to, double bend) {
    final a = bodies[from].center, b = bodies[to].center;
    final long = math.max(1.0, apart(a, b));
    final middle = between(a, b, .5);
    final control = (
      x: middle.x - (b.y - a.y) / long * bend * 2,
      y: middle.y + (b.x - a.x) / long * bend * 2,
    );
    final count = math.max(6, (long + bend.abs()) ~/ _step);
    return [
      for (var i = 0; i <= count; i++)
        between(
          between(a, control, i / count),
          between(control, b, i / count),
          i / count,
        ),
    ];
  }

  List<Spot>? clear(List<Spot> path, int from, int to) {
    var start = 0, end = path.length - 1;
    for (var i = 0; i < path.length ~/ 2; i++) {
      if (bodies[from].holds(path[i])) start = i + 1;
    }
    for (var i = path.length - 1; i >= path.length ~/ 2; i--) {
      if (bodies[to].holds(path[i])) end = i - 1;
    }
    if (end - start < 2) return null;
    final open = path.sublist(start, end + 1);
    for (final spot in open) {
      if (spot.x < 3 || spot.x > width - 3) return null;
      if (spot.y < 3 || spot.y > height - 3) return null;
      for (final body in bodies) {
        if (body.holds(spot)) return null;
      }
    }
    return open;
  }

  List<Spot>? around(int from, int to, Iterable<List<Spot>> taken) =>
      _around(from, to, taken, roomy: true) ??
      _around(from, to, taken, roomy: false);

  List<Spot>? _around(
    int from,
    int to,
    Iterable<List<Spot>> taken, {
    required bool roomy,
  }) {
    final wide = (width / _cell).ceil() + 1, tall = (height / _cell).ceil() + 1;
    final others = [
      for (final (i, body) in bodies.indexed)
        if (i != from && i != to) body,
    ];
    Spot spot(int cell) => (x: cell % wide * _cell, y: cell ~/ wide * _cell);
    bool blocked(Spot at) =>
        others.any((body) => roomy ? body.nears(at) : body.holds(at));
    bool shut(int cell) {
      final at = spot(cell);
      if (at.x < 4 || at.x > width - 4 || at.y < 4 || at.y > height - 4) {
        return true;
      }
      return blocked(at);
    }

    int cellAt(Spot at) =>
        (at.y / _cell).round() * wide + (at.x / _cell).round();
    final goal = cellAt(bodies[to].center), start = cellAt(bodies[from].center);
    final aim = spot(goal);
    final worn = <int>{
      for (final path in taken)
        for (var i = 0; i < path.length; i += 2)
          for (final (dx, dy) in const [
            (0, 0),
            (4, 0),
            (-4, 0),
            (0, 4),
            (0, -4),
          ])
            cellAt((x: path[i].x + dx, y: path[i].y + dy)),
    };
    final cost = <int, double>{start: 0}, came = <int, int>{};
    final done = <int>{};
    final open = PriorityQueue<(double, int)>((a, b) {
      final order = a.$1.compareTo(b.$1);
      return order != 0 ? order : a.$2.compareTo(b.$2);
    })..add((0, start));
    while (open.isNotEmpty) {
      final (_, cell) = open.removeFirst();
      if (!done.add(cell)) continue;
      if (cell == goal) break;
      final column = cell % wide, row = cell ~/ wide;
      for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
          if (dx == 0 && dy == 0) continue;
          final x = column + dx, y = row + dy;
          if (x < 0 || y < 0 || x >= wide || y >= tall) continue;
          final next = y * wide + x;
          if (done.contains(next) || shut(next)) continue;
          final spent =
              cost[cell]! +
              (dx == 0 || dy == 0 ? 1 : 1.4142) +
              (worn.contains(next) ? 1.5 : 0);
          if (spent >= (cost[next] ?? double.infinity)) continue;
          cost[next] = spent;
          came[next] = cell;
          open.add((spent + apart(spot(next), aim) / _cell, next));
        }
      }
    }
    if (!came.containsKey(goal)) return null;
    final trail = <Spot>[];
    for (int? cell = goal; cell != null; cell = came[cell]) {
      trail.add(spot(cell));
    }
    final path = trail.reversed.toList();
    path[0] = bodies[from].center;
    path[path.length - 1] = bodies[to].center;
    bool sees(Spot a, Spot b) {
      final count = math.max(1, (apart(a, b) / 3).ceil());
      for (var i = 0; i <= count; i++) {
        final at = between(a, b, i / count);
        if (blocked(at)) return false;
      }
      return true;
    }

    final bends = [path.first];
    for (var i = 0; i < path.length - 1;) {
      var next = i + 1;
      for (var far = path.length - 1; far > next; far--) {
        if (sees(path[i], path[far]) &&
            !_worn(path[i], path[far], worn, cellAt)) {
          next = far;
          break;
        }
      }
      bends.add(path[next]);
      i = next;
    }
    for (var rounds = 3; rounds >= 0; rounds--) {
      final open = clear(even(_rounded(bends, rounds)), from, to);
      if (open != null) return open;
    }
    return clear(even(path), from, to);
  }

  static bool _worn(Spot a, Spot b, Set<int> worn, int Function(Spot) cellAt) {
    final count = math.max(1, (apart(a, b) / 6).ceil());
    var used = 0;
    for (var i = 0; i <= count; i++) {
      if (worn.contains(cellAt(between(a, b, i / count)))) used++;
    }
    return used > 6;
  }

  static List<Spot> _rounded(List<Spot> bends, int rounds) {
    var line = bends;
    for (var i = 0; i < rounds; i++) {
      line = [
        line.first,
        for (var j = 0; j < line.length - 1; j++) ...[
          if (j > 0) between(line[j], line[j + 1], .25),
          if (j < line.length - 2) between(line[j], line[j + 1], .75),
        ],
        line.last,
      ];
    }
    return line;
  }

  static List<Spot> even(List<Spot> line) {
    final dense = <Spot>[line.first];
    for (var i = 1; i < line.length; i++) {
      final count = math.max(1, (apart(line[i - 1], line[i]) / _step).ceil());
      for (var j = 1; j <= count; j++) {
        dense.add(between(line[i - 1], line[i], j / count));
      }
    }
    return dense;
  }
}

double lengthOf(List<Spot> path) {
  var total = 0.0;
  for (var i = 1; i < path.length; i++) {
    total += apart(path[i - 1], path[i]);
  }
  return total;
}

int meetings(List<Spot> one, List<Spot> two) {
  List<Spot> coarse(List<Spot> line) => [
    for (var i = 0; i <= 8; i++) line[((line.length - 1) * i / 8).round()],
  ];
  final a = coarse(one), b = coarse(two);
  var count = 0;
  for (var i = 1; i < a.length; i++) {
    for (var j = 1; j < b.length; j++) {
      if (crosses(a[i - 1], a[i], b[j - 1], b[j])) count++;
    }
  }
  return count;
}
