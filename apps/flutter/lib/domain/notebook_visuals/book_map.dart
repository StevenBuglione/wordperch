import 'package:collection/collection.dart';

import 'note_source.dart';

enum ThingKind { person, place, thing, idea }

class ThingMoment {
  const ThingMoment(
    this.chapter,
    this.words, {
    this.sources = const [],
    this.gone = false,
  });
  final int chapter;
  final String words;
  final List<NoteSource> sources;
  final bool gone;
}

class MapThing {
  const MapThing({
    required this.id,
    required this.name,
    required this.kind,
    required this.moments,
  });
  final String id, name;
  final ThingKind kind;
  final List<ThingMoment> moments;

  ThingMoment? at(int chapter) =>
      moments.lastWhereOrNull((moment) => moment.chapter <= chapter);
}

class TieMoment {
  const TieMoment(this.chapter, this.words, {this.sources = const []});
  const TieMoment.ends(this.chapter) : words = '', sources = const [];
  final int chapter;
  final String words;
  final List<NoteSource> sources;
}

class MapTie {
  const MapTie(this.from, this.to, this.moments);
  final String from, to;
  final List<TieMoment> moments;

  bool touches(String id) => from == id || to == id;
  String other(String id) => id == from ? to : from;
}

class BookMap {
  const BookMap._(this.things, this.ties, this.first, this.last);

  factory BookMap(
    List<MapThing> things,
    List<MapTie> ties, {
    int? chapters,
    int most = 24,
  }) {
    final known = <String, MapThing>{};
    for (final thing in things) {
      if (thing.moments.isEmpty || thing.name.trim().isEmpty) continue;
      known.putIfAbsent(
        thing.id,
        () => MapThing(
          id: thing.id,
          name: thing.name.trim(),
          kind: thing.kind,
          moments: thing.moments.sorted(
            (a, b) => a.chapter.compareTo(b.chapter),
          ),
        ),
      );
    }
    final pairs = <(String, String), List<TieMoment>>{};
    for (final tie in ties) {
      if (tie.from == tie.to || tie.moments.isEmpty) continue;
      if (!known.containsKey(tie.from) || !known.containsKey(tie.to)) continue;
      final back = (tie.to, tie.from);
      final pair = pairs.containsKey(back) ? back : (tie.from, tie.to);
      (pairs[pair] ??= []).addAll(tie.moments);
    }
    final weight = <String, int>{
      for (final thing in known.values) thing.id: thing.moments.length,
    };
    for (final (from, to) in pairs.keys) {
      weight[from] = weight[from]! + 3;
      weight[to] = weight[to]! + 3;
    }
    final kept = known.values
        .sorted((a, b) => weight[b.id]!.compareTo(weight[a.id]!))
        .take(most)
        .map((thing) => thing.id)
        .toSet();
    final shown = [
      for (final thing in known.values)
        if (kept.contains(thing.id)) thing,
    ];
    final joined = [
      for (final MapEntry(key: (from, to), value: moments) in pairs.entries)
        if (kept.contains(from) && kept.contains(to))
          MapTie(
            from,
            to,
            moments.sorted((a, b) => a.chapter.compareTo(b.chapter)),
          ),
    ];
    final all = [
      for (final thing in shown)
        for (final moment in thing.moments) moment.chapter,
      for (final tie in joined)
        for (final moment in tie.moments) moment.chapter,
    ];
    final first = all.minOrNull ?? 1;
    final last = all.maxOrNull ?? first;
    return BookMap._(
      List.unmodifiable(shown),
      List.unmodifiable(joined),
      chapters == null || first < 1 ? first : 1,
      chapters == null || chapters < last ? last : chapters,
    );
  }

  final List<MapThing> things;
  final List<MapTie> ties;
  final int first, last;

  bool get isEmpty => things.isEmpty;
  bool get changes => last > first;

  MapThing? thing(String? id) =>
      things.firstWhereOrNull((thing) => thing.id == id);

  TieMoment? tieAt(MapTie tie, int chapter) {
    if (thing(tie.from)?.at(chapter) == null) return null;
    if (thing(tie.to)?.at(chapter) == null) return null;
    final moment = tie.moments.lastWhereOrNull(
      (moment) => moment.chapter <= chapter,
    );
    return moment == null || moment.words.trim().isEmpty ? null : moment;
  }

  List<NoteSource> sourcesOf(String id, int chapter) => {
    ...?thing(id)?.at(chapter)?.sources,
    for (final tie in ties)
      if (tie.touches(id)) ...?tieAt(tie, chapter)?.sources,
  }.toList();

  List<({MapThing other, String words})> tiesOf(String id, int chapter) => [
    for (final tie in ties)
      if (tie.touches(id))
        if (tieAt(tie, chapter) case final moment?)
          (other: thing(tie.other(id))!, words: moment.words),
  ];

  Map<String, int> get reach {
    final count = {for (final thing in things) thing.id: 0};
    for (final tie in ties) {
      count[tie.from] = count[tie.from]! + 1;
      count[tie.to] = count[tie.to]! + 1;
    }
    return count;
  }

  MapThing? get main {
    final count = reach;
    MapThing? best;
    for (final thing in things) {
      if (best == null || count[thing.id]! > count[best.id]!) best = thing;
    }
    return best;
  }

  Map<String, int> get steps {
    final far = <String, int>{};
    for (final start in [
      ?main,
      ...things.where((thing) => thing.id != main?.id),
    ]) {
      if (far.containsKey(start.id)) continue;
      far[start.id] = 0;
      final waiting = [start.id];
      while (waiting.isNotEmpty) {
        final id = waiting.removeAt(0);
        for (final tie in ties.where((tie) => tie.touches(id))) {
          final next = tie.other(id);
          if (far.containsKey(next)) continue;
          far[next] = far[id]! + 1;
          waiting.add(next);
        }
      }
    }
    return far;
  }
}
