typedef StoryRow = Map<String, Object?>;

List<StoryRow> storyRows(Object? raw) => [
  if (raw is List)
    for (final row in raw)
      if (row is Map) row.cast<String, Object?>(),
];

StoryRow storyRow(Object? raw) =>
    raw is Map ? raw.cast<String, Object?>() : const {};

extension StoryFields on StoryRow {
  String words(String key) => switch (this[key]) {
    final String text => text.trim(),
    _ => '',
  };
  double amount(String key, [double other = 0]) => switch (this[key]) {
    final num value when value.isFinite => value.toDouble(),
    _ => other,
  };
  int count(String key, [int other = 0]) => amount(key, other * 1.0).round();
  bool yes(String key) => this[key] == true;
  List<String> all(String key) => switch (this[key]) {
    final List<Object?> rows => rows.whereType<String>().toList(),
    _ => const [],
  };
}

class StoryBook {
  const StoryBook({
    required this.title,
    required this.sizes,
    required this.place,
    required this.within,
    required this.since,
    this.away = '',
    this.lastLine = '',
    this.names = const [],
  });

  factory StoryBook.of(Object? raw) {
    final row = storyRow(raw);
    final sizes = switch (row['sizes']) {
      final List<Object?> all => [
        for (final size in all)
          if (size is num && size > 0) size.toDouble(),
      ],
      _ => <double>[],
    };
    final place = row.count('place', 1).clamp(1, 100000);
    return StoryBook(
      title: row.words('title'),
      sizes: sizes,
      place: place,
      within: row.amount('within').clamp(0, 1),
      since: row.count('since', 1).clamp(1, place),
      away: row.words('away'),
      lastLine: row.words('lastLine'),
      names: row.all('names'),
    );
  }

  final String title, away, lastLine;
  final List<double> sizes;
  final List<String> names;
  final int place, since;
  final double within;

  double size(int chapter) =>
      chapter > 0 && chapter <= sizes.length ? sizes[chapter - 1] : 1;

  bool read(int chapter, double at) =>
      chapter < place || chapter == place && at <= within;

  double along(int from, int to, int chapter, double at) {
    var before = 0.0, whole = 0.0;
    for (var c = from; c <= to; c++) {
      if (c < chapter) before += size(c);
      whole += size(c);
    }
    if (whole <= 0) return 0;
    return ((before + size(chapter) * at.clamp(0, 1)) / whole).clamp(0, 1);
  }

  (int, double) placeAt(int from, int to, double along) {
    var whole = 0.0;
    for (var c = from; c <= to; c++) {
      whole += size(c);
    }
    var left = along.clamp(0, 1) * whole;
    for (var c = from; c < to; c++) {
      if (left <= size(c)) return (c, left / size(c));
      left -= size(c);
    }
    return (to, (left / size(to)).clamp(0, 1));
  }
}

class StoryMoment {
  const StoryMoment({
    required this.id,
    required this.chapter,
    required this.at,
    required this.title,
    required this.telling,
    required this.more,
    required this.passage,
    required this.lit,
    required this.who,
    required this.where,
    required this.marked,
  });

  factory StoryMoment.of(StoryRow row) => StoryMoment(
    id: row.words('id'),
    chapter: row.count('chapter', 1),
    at: row.amount('at', .5).clamp(0, 1),
    title: row.words('title'),
    telling: row.words('telling'),
    more: row.words('more'),
    passage: row.words('passage'),
    lit: row.words('lit'),
    who: row.all('who'),
    where: row.words('where'),
    marked: row.yes('marked'),
  );

  final String id, title, telling, more, passage, lit, where;
  final int chapter;
  final double at;
  final List<String> who;
  final bool marked;

  bool get told => title.isNotEmpty;
  String get line => told && lit.isNotEmpty ? lit : passage;
}

List<StoryMoment> storyMoments(Object? raw, StoryBook book) =>
    [
      for (final row in storyRows(raw))
        if (StoryMoment.of(row) case final moment
            when book.read(moment.chapter, moment.at) &&
                moment.passage.isNotEmpty)
          moment,
    ]..sort(
      (a, b) => a.chapter == b.chapter
          ? a.at.compareTo(b.at)
          : a.chapter.compareTo(b.chapter),
    );

enum StoryKind { person, idea, place }

class StoryPerson {
  const StoryPerson({
    required this.id,
    required this.name,
    required this.short,
    required this.kind,
    required this.line,
    required this.since,
    required this.met,
    required this.seen,
    this.tone = 0,
  });

  StoryPerson toned(int tone) => StoryPerson(
    id: id,
    name: name,
    short: short,
    kind: kind,
    line: line,
    since: since,
    met: met,
    seen: seen,
    tone: tone,
  );

  factory StoryPerson.of(StoryRow row) {
    final name = row.words('name');
    final short = row.words('short');
    return StoryPerson(
      id: row.words('id'),
      name: name,
      short: short.isEmpty ? name : short,
      kind: StoryKind.values.firstWhere(
        (kind) => kind.name == row['kind'],
        orElse: () => StoryKind.person,
      ),
      line: row.words('line'),
      since: row.count('since', 1),
      met: row.words('met'),
      seen: switch (row['seen']) {
        final List<Object?> all => [
          for (final n in all)
            if (n is num) n.toDouble(),
        ],
        _ => const [],
      },
    );
  }

  final String id, name, short, line, met;
  final StoryKind kind;
  final int since, tone;
  final List<double> seen;

  static const _titles = {
    'mr',
    'mrs',
    'ms',
    'miss',
    'dr',
    'sir',
    'lady',
    'lord',
    'captain',
    'colonel',
    'professor',
    'the',
  };

  String get letters {
    final parts = [
      for (final part in name.split(RegExp(r'\s+')))
        if (part.isNotEmpty &&
            !_titles.contains(part.toLowerCase().replaceAll('.', '')))
          part,
    ];
    if (parts.isEmpty) return '';
    final first = String.fromCharCode(parts.first.runes.first).toUpperCase();
    if (parts.length == 1) return first;
    return first + String.fromCharCode(parts.last.runes.first).toUpperCase();
  }
}

List<StoryPerson> storyPeople(Object? raw, StoryBook book) {
  final people = [
    for (final row in storyRows(raw))
      if (StoryPerson.of(row) case final person
          when person.id.isNotEmpty &&
              person.name.isNotEmpty &&
              person.since <= book.place)
        person,
  ];
  final met = [...people]
    ..sort(
      (a, b) => a.since == b.since
          ? a.id.compareTo(b.id)
          : a.since.compareTo(b.since),
    );
  return [for (final person in people) person.toned(met.indexOf(person))];
}

String quoted(String words) =>
    words.startsWith('“') || words.startsWith('"') ? words : '“$words”';

typedef StoryBond = ({String from, String to, String there, String back});

List<StoryBond> storyBonds(Object? raw, StoryBook book) => [
  for (final row in storyRows(raw))
    if (row.count('since', 1) <= book.place)
      (
        from: row.words('from'),
        to: row.words('to'),
        there: row.words('there'),
        back: row.words('back'),
      ),
];
