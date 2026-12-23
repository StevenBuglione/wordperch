import 'dart:math' as math;

typedef EdgeChapter = ({int number, String title, double size});
typedef EdgeHit = ({int chapter, double? at, double much});
typedef EdgePerson = ({String id, String name, List<EdgeHit> on});
typedef EdgeMoment = ({
  String id,
  Set<String> who,
  int chapter,
  double at,
  String quote,
});
typedef EdgeDeed = ({int chapter, String words});
typedef EdgeRun = ({int first, int last, double at, double much});
typedef EdgeSlice = ({int chapter, double from, double to});

enum Meeting { unknown, never, chapters, pages }

class EdgeLayout {
  EdgeLayout(this.chapters, {int lines = 112}) {
    final whole = chapters.fold(0.0, (sum, c) => sum + c.size);
    for (final c in chapters) {
      final count = math.max(3, (lines * c.size / whole).round());
      starts.add(slices.length);
      for (var i = 0; i < count; i++) {
        slices.add((chapter: c.number, from: i / count, to: (i + 1) / count));
      }
    }
  }
  final List<EdgeChapter> chapters;
  final slices = <EdgeSlice>[];
  final starts = <int>[];

  List<double> presence(EdgePerson person) => [
    for (final slice in slices)
      person.on
          .where((hit) => hit.chapter == slice.chapter)
          .where(
            (hit) => switch (hit.at) {
              null => true,
              final at =>
                at >= slice.from && (at < slice.to || slice.to == 1 && at >= 1),
            },
          )
          .fold(0.0, (most, hit) => math.max(most, hit.much)),
  ];

  int sliceOf(int chapter, double at) {
    var found = 0;
    for (final (i, slice) in slices.indexed) {
      if (slice.chapter != chapter) continue;
      found = i;
      if (at < slice.to) break;
    }
    return found;
  }

  List<int> chaptersOf(EdgePerson person) => [
    for (final c in chapters)
      if (person.on.any((hit) => hit.chapter == c.number && hit.much > 0))
        c.number,
  ];

  List<int> together(EdgePerson a, EdgePerson b) {
    final one = presence(a), two = presence(b);
    return {
      for (final (i, slice) in slices.indexed)
        if (one[i] > 0 && two[i] > 0) slice.chapter,
    }.toList();
  }

  (Meeting, int) meeting(EdgePerson a, EdgePerson b) {
    final one = chaptersOf(a), two = chaptersOf(b);
    if (one.isEmpty || two.isEmpty) return (Meeting.unknown, 0);
    final pages = together(a, b);
    if (pages.isNotEmpty) return (Meeting.pages, pages.length);
    final shared = one.where(two.contains).length;
    return (shared == 0 ? Meeting.never : Meeting.chapters, shared);
  }

  List<EdgeRun> runs(List<double> presence) {
    final found = <EdgeRun>[];
    var from = -1, last = -1;
    void close() {
      if (from < 0) return;
      found.add((
        first: slices[from].chapter,
        last: slices[last].chapter,
        at: (from + last) / 2,
        much: [
          for (var i = from; i <= last; i++) presence[i],
        ].fold(0, math.max),
      ));
      from = -1;
    }

    for (var i = 0; i < slices.length; i++) {
      if (presence[i] <= 0) continue;
      if (from >= 0 && i - last > 3) close();
      if (from < 0) from = i;
      last = i;
    }
    close();
    return found;
  }

  double middle(int chapter, List<double> presence) {
    final own = [
      for (final (i, slice) in slices.indexed)
        if (slice.chapter == chapter) i,
    ];
    if (own.isEmpty) return 0;
    final lit = [
      for (final i in own)
        if (i < presence.length && presence[i] > 0) i,
    ];
    final among = lit.isEmpty ? own : lit;
    return (among.first + among.last) / 2;
  }
}

class EdgeFan {
  EdgeFan(
    this.count, {
    required double left,
    double at = 0,
    double open = 0,
    double spread = 1,
  }) : unread = left <= 0 ? 0 : (12 + 44 * left.clamp(0, 1)).round() {
    final whole = 14 + 26 * left.clamp(0.0, 1.0);
    final reach = unread == 0 ? _low : _low + whole;
    var sum = 0.0;
    final middles = <double>[];
    for (var i = 0; i < count; i++) {
      final off = (i - at) / 7.5;
      final wide =
          .75 +
          .5 * math.sin(math.pi * (i + .5) / count) +
          open * 6.5 * math.exp(-off * off);
      sum += wide;
      middles.add(sum - wide / 2);
    }
    double fallen(double angle) => 90 + (angle - 90) * spread;
    for (final middle in middles) {
      angles.add(fallen(_high - middle / sum * (_high - reach)));
    }
    for (var i = 0; i < unread; i++) {
      angles.add(fallen(reach - 5 - (whole - 5) * i / unread));
    }
  }
  static const _high = 171.0, _low = 9.0;
  final int count, unread;
  final angles = <double>[];

  int nearest(double angle) {
    var found = 0;
    for (var i = 1; i < count; i++) {
      if ((angles[i] - angle).abs() < (angles[found] - angle).abs()) found = i;
    }
    return found;
  }
}
