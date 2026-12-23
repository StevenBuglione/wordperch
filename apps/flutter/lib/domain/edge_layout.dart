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
typedef EdgeSlice = ({int chapter, double from, double to});

class EdgeLayout {
  EdgeLayout(this.chapters, {int lines = 72}) {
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
}
