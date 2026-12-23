import 'dart:math' as math;

import 'book_map.dart';
import 'map_paths.dart';
import 'map_seats.dart';
import 'map_space.dart';

typedef Measure<T> = Extent Function(T thing, double widest);

class PlacedThing {
  const PlacedThing(this.thing, this.center, this.radius, this.name);
  final MapThing thing;
  final Spot center;
  final double radius;
  final Area name;
}

class PlacedTie {
  const PlacedTie(this.tie, this.path, this.label, {required this.open});
  final MapTie tie;
  final List<Spot> path;
  final Area? label;
  final bool open;
}

class MapLayout {
  const MapLayout({
    required this.width,
    required this.height,
    required this.things,
    required this.ties,
  });

  factory MapLayout.of(
    BookMap map, {
    required double width,
    required Measure<MapThing> name,
    required Measure<MapTie> label,
    double scale = 1,
  }) {
    if (map.isEmpty) {
      return MapLayout(
        width: width,
        height: 0,
        things: const [],
        ties: const [],
      );
    }
    final plan = SeatPlan.of(map.things.length, width, scale: scale);
    final sizes = {
      for (final thing in map.things) thing.id: name(thing, plan.nameWidth),
    };
    final words = [
      for (final tie in map.ties) label(tie, math.min(width - 24, 150 * scale)),
    ];
    final seatings = seatThings(map, plan, [
      for (final size in words) size.width,
    ]);
    MapLayout? best;
    for (final seated in seatings) {
      final next = MapLayout._seated(map, plan, seated, sizes, words);
      if (best == null || next._flaws < best._flaws) best = next;
    }
    return best!;
  }

  factory MapLayout._seated(
    BookMap map,
    SeatPlan plan,
    Map<String, int> seated,
    Map<String, Extent> sizes,
    List<Extent> words,
  ) {
    final width = plan.width;
    final tallest = words.fold(
      0.0,
      (most, size) => math.max(most, size.height),
    );
    final gutter = math.max(plan.gutter, tallest + 16);
    final tops = <double>[];
    var y = map.ties.isEmpty ? 6.0 : tallest + 10;
    for (var row = 0; row < plan.rows.length; row++) {
      final held = [
        for (final thing in map.things)
          if (plan.seats[seated[thing.id]!].row == row) thing.id,
      ];
      final uneven = plan.rows[row] > 2 ? 8.0 : 0.0;
      tops.add(y + uneven);
      final names = held.fold(
        0.0,
        (most, id) => math.max(most, sizes[id]!.height),
      );
      y += uneven * 2 + plan.orb + _drop + names;
      if (row < plan.rows.length - 1) y += gutter;
    }
    final height = y + (map.ties.isEmpty ? 4 : 14);
    final radius = plan.orb / 2;
    final things = [
      for (final thing in map.things)
        () {
          final seat = plan.seats[seated[thing.id]!];
          final center = (x: seat.x, y: tops[seat.row] + seat.lift + radius);
          final size = sizes[thing.id]!;
          return PlacedThing(
            thing,
            center,
            radius,
            Area(
              center.x - size.width / 2,
              center.y + radius + _drop,
              center.x + size.width / 2,
              center.y + radius + _drop + size.height,
            ),
          );
        }(),
    ];
    return MapLayout(
      width: width,
      height: height,
      things: things,
      ties: _route(map, things, words, width, height),
    );
  }

  static const _drop = 5.0;
  static const _bends = [0.0, 10.0, 22.0, 36.0, 52.0, 72.0, 96.0];
  static const _stops = [
    .5,
    .44,
    .56,
    .38,
    .62,
    .32,
    .68,
    .26,
    .74,
    .2,
    .8,
    .14,
    .86,
  ];

  final double width, height;
  final List<PlacedThing> things;
  final List<PlacedTie> ties;

  double get _flaws {
    var total = height * .1;
    for (final (i, tie) in ties.indexed) {
      total += lengthOf(tie.path) * .06;
      if (tie.label == null) {
        total += 70;
      } else if (!tie.open) {
        total += 24;
      }
      if (tie.label case final label?) {
        final bare = lengthOf(tie.path) - math.min(label.width, label.height);
        if (bare < 26) total += 26 - bare;
        final near = label.grown(9, 7);
        for (final other in ties.skip(i + 1)) {
          if (other.label?.meets(near) ?? false) total += 22;
        }
      }
      for (final thing in things) {
        if (tie.tie.touches(thing.thing.id)) continue;
        final near = thing.name.grown(8, 5);
        if (tie.path.any(near.holds)) total += 16;
      }
      for (final other in ties.skip(i + 1)) {
        if (tie.path.isEmpty || other.path.isEmpty) continue;
        total += meetings(tie.path, other.path) * 14;
      }
    }
    return total;
  }

  bool get busy => ties.length > 12;

  static List<PlacedTie> _route(
    BookMap map,
    List<PlacedThing> things,
    List<Extent> words,
    double width,
    double height,
  ) {
    final index = {
      for (final (i, placed) in things.indexed) placed.thing.id: i,
    };
    final finder = PathFinder(
      [
        for (final placed in things)
          Body(placed.center, placed.radius, placed.name),
      ],
      width,
      height,
    );
    final page = Area(2, 2, width - 2, height - 2);
    final order = List.generate(map.ties.length, (i) => i)
      ..sort((a, b) {
        double long(int i) => apart(
          things[index[map.ties[i].from]!].center,
          things[index[map.ties[i].to]!].center,
        );
        final shorter = long(a).compareTo(long(b));
        return shorter != 0 ? shorter : a.compareTo(b);
      });
    final done = <int, ({List<Spot> path, Area? label})>{};

    ({Area label, double cost})? fit(int tie, List<Spot> path) {
      ({Area label, double cost})? best;
      for (final stop in _stops) {
        final at = path[((path.length - 1) * stop).round()];
        final area = Area.around(at, words[tie]);
        if (!area.within(page)) continue;
        final room = area.grown(3, 2);
        if (finder.bodies.any((body) => body.meets(room))) continue;
        var cost = (stop - .5).abs() * 26;
        var shut = false;
        for (final MapEntry(key: other, value: placed) in done.entries) {
          final label = placed.label;
          if (label != null && label.meets(room)) {
            final joined =
                map.ties[other].touches(map.ties[tie].from) ||
                map.ties[other].touches(map.ties[tie].to);
            if (joined) {
              shut = true;
              break;
            }
            cost += 40;
          }
          for (var i = 0; i < placed.path.length; i += 2) {
            if (!area.holds(placed.path[i])) continue;
            cost += 14;
            break;
          }
        }
        if (shut) continue;
        if (best == null || cost < best.cost) best = (label: area, cost: cost);
      }
      return best;
    }

    for (final tie in order) {
      final from = index[map.ties[tie].from]!, to = index[map.ties[tie].to]!;
      ({List<Spot> path, Area? label, double cost})? best;
      for (final size in _bends) {
        if (best != null && size * .5 > best.cost) break;
        for (final bend in size == 0 ? const [0.0] : [size, -size]) {
          final path = finder.clear(finder.bow(from, to, bend), from, to);
          if (path == null) continue;
          var cost = size * .5;
          for (final placed in done.values) {
            cost += meetings(path, placed.path) * 16;
          }
          final spot = fit(tie, path);
          cost += spot?.cost ?? 70;
          if (best == null || cost < best.cost) {
            best = (path: path, label: spot?.label, cost: cost);
          }
        }
      }
      if (best == null) {
        final path = finder.around(from, to, [
          for (final placed in done.values) placed.path,
        ]);
        if (path != null) {
          best = (path: path, label: fit(tie, path)?.label, cost: 0);
        }
      }
      done[tie] = (path: best?.path ?? const [], label: best?.label);
    }
    final open = <int>{};
    for (final tie in order) {
      final label = done[tie]!.label;
      if (label == null) continue;
      final free = open.every((other) => !done[other]!.label!.meets(label));
      if (free) open.add(tie);
    }
    return [
      for (final (i, tie) in map.ties.indexed)
        PlacedTie(tie, done[i]!.path, done[i]!.label, open: open.contains(i)),
    ];
  }

  Set<MapTie> labelled(String? chosen, Set<MapTie> alive, Set<MapTie> fresh) {
    final shown = [
      for (final placed in ties)
        if (alive.contains(placed.tie) && placed.label != null)
          if (chosen != null && placed.tie.touches(chosen)) placed,
    ];
    for (final placed in ties) {
      if (!alive.contains(placed.tie) || !placed.open) continue;
      if (chosen != null && placed.tie.touches(chosen)) continue;
      if (busy && !fresh.contains(placed.tie)) continue;
      if (shown.any((other) => other.label!.grown(2).meets(placed.label!))) {
        continue;
      }
      shown.add(placed);
    }
    return {for (final placed in shown) placed.tie};
  }
}
