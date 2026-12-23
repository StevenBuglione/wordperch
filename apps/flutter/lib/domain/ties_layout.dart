import 'dart:math' as math;

typedef TieNode = ({String id, String name, String detail});
typedef TieLink = ({
  String from,
  String to,
  String label,
  bool cause,
  bool imagined,
});
typedef Spot = math.Point<double>;

class TiesLayout {
  final spots = <String, Spot>{};
  static const _around = <Spot>[
    Spot(0, -1),
    Spot(.62, .74),
    Spot(-.66, .58),
    Spot(-.6, -.62),
    Spot(.66, -.5),
    Spot(0, 1.08),
    Spot(-1.1, -.04),
    Spot(1.1, .1),
  ];

  void place(
    List<TieNode> nodes,
    List<TieLink> links,
    String? focus, {
    required bool ring,
  }) {
    if (ring) {
      spots.clear();
      for (final (i, node) in nodes.indexed) {
        final turn = i / nodes.length * math.pi * 2 - math.pi / 2;
        spots[node.id] = Spot(math.cos(turn), math.sin(turn));
      }
      return;
    }
    final known = nodes.map((n) => n.id).toSet();
    spots.removeWhere((id, _) => !known.contains(id));
    if (nodes.isEmpty) return;
    final first = known.contains(focus) ? focus! : nodes.first.id;
    if (spots.isEmpty) spots[first] = const Spot(0, 0);
    var grew = true;
    while (grew) {
      grew = false;
      final order = [
        first,
        ...spots.keys.where((id) => id != first),
      ].where(spots.containsKey).toList();
      for (final id in order) {
        for (final link in links) {
          final other = link.from == id
              ? link.to
              : link.to == id
              ? link.from
              : null;
          if (other == null ||
              spots.containsKey(other) ||
              !known.contains(other)) {
            continue;
          }
          spots[other] = _free(spots[id]!);
          grew = true;
        }
      }
    }
    for (final node in nodes) {
      spots.putIfAbsent(node.id, () => _free(spots[first]!));
    }
  }

  Spot _free(Spot from) {
    Spot? best;
    var room = -1.0;
    for (final step in _around) {
      final at = from + step;
      final near = spots.values
          .map(
            (s) => math.sqrt(
              math.pow((s.x - at.x) * .8, 2) + math.pow((s.y - at.y) * 1.5, 2),
            ),
          )
          .fold(double.infinity, math.min);
      if (near > .72) return at;
      if (near > room) {
        room = near;
        best = at;
      }
    }
    return best!;
  }
}
