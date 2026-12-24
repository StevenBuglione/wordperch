import 'dart:math' as math;

import 'book_map.dart';
import 'map_space.dart';

typedef Seat = ({double x, int row, double lift});

class SeatPlan {
  SeatPlan._({
    required this.width,
    required this.rows,
    required this.seats,
    required this.orb,
    required this.nameWidth,
    required this.gutter,
  });

  factory SeatPlan.of(int count, double width, {double scale = 1}) {
    final widest = math.max(1, (width / (84 + 60 * (scale - 1))).floor());
    final columns = math.min(
      widest,
      count <= 2
          ? 2
          : count <= 5
          ? 2
          : count <= 13
          ? 3
          : 4,
    );
    final rows = rowsFor(count, columns);
    final most = rows.fold(1, math.max);
    final spacing = most == 1 ? width : (width + 16) / most;
    final nameWidth = math.min(spacing - 16, 104 * scale);
    final half = nameWidth / 2;
    final step = most == 1 ? 0.0 : (width - nameWidth) / (most - 1);
    final seats = <Seat>[];
    for (final (row, held) in rows.indexed) {
      for (var i = 0; i < held; i++) {
        final x = switch (held) {
          1 => width / 2,
          _ when held == most => half + step * i,
          _ => _spread(i, held, most, half, step, width),
        };
        final edge = i == 0 || i == held - 1;
        seats.add((x: x, row: row, lift: held < 3 ? 0 : (edge ? 8 : -8)));
      }
    }
    return SeatPlan._(
      width: width,
      rows: rows,
      seats: seats,
      orb: (rows.length <= 4 ? 46 : 40) * math.min(scale, 1.2),
      nameWidth: nameWidth,
      gutter: switch (rows.length) {
        <= 3 => 60,
        4 => 52,
        5 => 46,
        _ => 38,
      },
    );
  }

  static double _spread(
    int i,
    int held,
    int most,
    double half,
    double step,
    double width,
  ) {
    final start = width / 2 - step * (held - 1) / 2;
    final even = start + step * i;
    final lean = (i / (held - 1) - .5) * 2;
    return (even + lean * step * .2).clamp(half, width - half);
  }

  static List<int> rowsFor(int count, int columns) {
    if (count <= 0) return const [];
    if (columns == 1 || count == 1) return List.filled(count, 1);
    List<int> deal(int first) {
      final rows = <int>[];
      var left = count, next = first;
      while (left > 0) {
        final held = math.min(left, next);
        rows.add(held);
        left -= held;
        next = next == columns ? columns - 1 : columns;
      }
      return rows;
    }

    int flaws(List<int> rows) {
      var total = rows.length;
      for (var i = 1; i < rows.length; i++) {
        if (rows[i] == rows[i - 1]) total += 4;
      }
      return total;
    }

    final narrow = deal(columns - 1), wide = deal(columns);
    return flaws(wide) < flaws(narrow) ? wide : narrow;
  }

  final double width, orb, nameWidth, gutter;
  final List<int> rows;
  final List<Seat> seats;

  double get pitch => orb + gutter + 26;

  List<Spot> get rough => [
    for (final seat in seats) (x: seat.x, y: seat.row * pitch + seat.lift),
  ];
}

List<Map<String, int>> seatThings(
  BookMap map,
  SeatPlan plan,
  List<double> words,
) {
  final things = map.things;
  final count = things.length;
  final index = {for (final (i, thing) in things.indexed) thing.id: i};
  final ties = [for (final tie in map.ties) (index[tie.from]!, index[tie.to]!)];
  final near = List.generate(count, (_) => <int>[]);
  for (final (i, (a, b)) in ties.indexed) {
    near[a].add(i);
    near[b].add(i);
  }
  final spots = plan.rough;
  final center = (
    x: plan.width / 2,
    y: (plan.rows.length - 1) * plan.pitch / 2,
  );
  final byReach = List.generate(count, (i) => i)
    ..sort((a, b) {
      final reach = near[b].length.compareTo(near[a].length);
      return reach != 0 ? reach : a.compareTo(b);
    });
  final byCenter = List.generate(count, (i) => i)
    ..sort((a, b) {
      final far = apart(spots[a], center).compareTo(apart(spots[b], center));
      return far != 0 ? far : a.compareTo(b);
    });
  final seat = List.filled(count, 0);
  for (var i = 0; i < count; i++) {
    seat[byReach[i]] = byCenter[i];
  }
  final reach = plan.orb / 2 + 12;

  double alone(int tie) {
    final (a, b) = ties[tie];
    final from = spots[seat[a]], to = spots[seat[b]];
    final long = apart(from, to);
    var cost = long / plan.pitch * 9;
    if (long > plan.pitch * 1.7) cost += (long / plan.pitch - 1.7) * 14;
    if (plan.seats[seat[a]].row == plan.seats[seat[b]].row &&
        words[tie] + plan.orb + 18 > long) {
      cost += 16;
    }
    for (var i = 0; i < count; i++) {
      if (i == a || i == b) continue;
      if (_gap(spots[seat[i]], from, to) < reach) cost += 46;
    }
    return cost;
  }

  double pair(int one, int two) {
    final (a, b) = ties[one];
    final (c, d) = ties[two];
    if (a == c || a == d || b == c || b == d) return 0;
    return crosses(
          spots[seat[a]],
          spots[seat[b]],
          spots[seat[c]],
          spots[seat[d]],
        )
        ? 34
        : 0;
  }

  double around(int thing, [int? partner]) {
    var cost = 0.0;
    final own = {
      ...near[thing],
      if (partner != null) ...near[partner],
    }.toList();
    for (final tie in own) {
      cost += alone(tie);
      for (var other = 0; other < ties.length; other++) {
        if (other == tie || (own.contains(other) && other < tie)) continue;
        cost += pair(tie, other);
      }
    }
    for (final moved in [thing, ?partner]) {
      for (var tie = 0; tie < ties.length; tie++) {
        if (own.contains(tie)) continue;
        final (a, b) = ties[tie];
        if (_gap(spots[seat[moved]], spots[seat[a]], spots[seat[b]]) < reach) {
          cost += 46;
        }
      }
      cost += _pull(near[moved].length) * apart(spots[seat[moved]], center);
    }
    return cost;
  }

  double whole() {
    var cost = 0.0;
    for (var tie = 0; tie < ties.length; tie++) {
      cost += alone(tie);
      for (var other = tie + 1; other < ties.length; other++) {
        cost += pair(tie, other);
      }
    }
    for (var i = 0; i < count; i++) {
      cost += _pull(near[i].length) * apart(spots[seat[i]], center);
    }
    return cost;
  }

  final dice = SteadyDice();
  final tries = count < 3 || ties.isEmpty ? 0 : 220 + count * 50;
  final found = <String, (double, List<int>)>{
    seat.join(' '): (whole(), [...seat]),
  };
  final first = [...seat];
  for (var start = 0; start < (count < 14 ? 14 : 3) && tries > 0; start++) {
    seat.setAll(0, first);
    for (var turn = 0; turn < tries; turn++) {
      final a = dice.below(count);
      var b = dice.below(count - 1);
      if (b >= a) b++;
      if (near[a].isEmpty && near[b].isEmpty) continue;
      final before = around(a, b);
      _swap(seat, a, b);
      final after = around(a, b);
      if (after <= before) continue;
      final cooling = 1 - turn / tries;
      final heat = 26 * cooling * cooling;
      if (heat > .5 && dice.roll() < math.exp((before - after) / heat)) {
        continue;
      }
      _swap(seat, a, b);
    }
    for (var better = true, rounds = 0; better && rounds < 4; rounds++) {
      better = false;
      for (var a = 0; a < count; a++) {
        for (var b = a + 1; b < count; b++) {
          if (near[a].isEmpty && near[b].isEmpty) continue;
          final before = around(a, b);
          _swap(seat, a, b);
          if (around(a, b) < before - .001) {
            better = true;
          } else {
            _swap(seat, a, b);
          }
        }
      }
    }
    found[seat.join(' ')] ??= (whole(), [...seat]);
  }
  final ranked = found.values.toList()
    ..sort((a, b) {
      final order = a.$1.compareTo(b.$1);
      return order != 0 ? order : a.$2.join(' ').compareTo(b.$2.join(' '));
    });
  return [
    for (final (_, seat) in ranked.take(count < 14 ? 10 : 2))
      {for (final (i, thing) in things.indexed) thing.id: seat[i]},
  ];
}

double _pull(int ties) => ties < 3 ? .004 * ties : .022 * ties;

void _swap(List<int> seat, int a, int b) {
  final held = seat[a];
  seat[a] = seat[b];
  seat[b] = held;
}

double _gap(Spot at, Spot from, Spot to) {
  final dx = to.x - from.x, dy = to.y - from.y;
  final long = dx * dx + dy * dy;
  if (long == 0) return apart(at, from);
  final t = (((at.x - from.x) * dx + (at.y - from.y) * dy) / long).clamp(
    0.0,
    1.0,
  );
  return apart(at, (x: from.x + dx * t, y: from.y + dy * t));
}
