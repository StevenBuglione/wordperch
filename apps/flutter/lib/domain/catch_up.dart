enum CatchUpSize { nothing, line, leaf }

enum BookOpening { resumed, chosen, reread, finished }

class ReturnToBook {
  const ReturnToBook({
    required this.away,
    required this.read,
    this.opening = BookOpening.resumed,
    this.tells = true,
  });
  final Duration away, read;
  final BookOpening opening;
  final bool tells;

  static const _some = Duration(days: 2), _long = Duration(days: 21);
  static const _started = Duration(minutes: 10), _much = Duration(minutes: 60);

  CatchUpSize get size {
    if (opening != BookOpening.resumed || !tells) return CatchUpSize.nothing;
    if (away < _some || read < _started) return CatchUpSize.nothing;
    return away < _long || read < _much ? CatchUpSize.line : CatchUpSize.leaf;
  }
}

typedef BookSpot = ({int chapter, int offset});

bool _past(BookSpot spot, BookSpot other) =>
    spot.chapter > other.chapter ||
    spot.chapter == other.chapter && spot.offset > other.offset;

class KeptSpot {
  const KeptSpot._(this.kept, this.shown, this.elsewhere, this.held);
  const KeptSpot.lookingBack({required BookSpot kept, required BookSpot from})
    : this._(kept, from, null, true);

  final BookSpot kept, shown;
  final BookSpot? elsewhere;
  final bool held;

  BookSpot? get toSave => held ? null : kept;
  bool get offersElsewhere => elsewhere != null && _past(elsewhere!, shown);

  KeptSpot turnedTo(BookSpot page) {
    if (held && !_past(page, kept)) {
      return KeptSpot._(kept, page, elsewhere, true);
    }
    final still = elsewhere;
    return KeptSpot._(
      page,
      page,
      still == null || !_past(still, page) ? null : still,
      false,
    );
  }

  KeptSpot movedElsewhere(BookSpot spot) => _past(spot, kept)
      ? KeptSpot._(held ? spot : kept, shown, spot, held)
      : this;

  KeptSpot goElsewhere() => switch (elsewhere) {
    final spot? => KeptSpot._(spot, spot, null, false),
    null => this,
  };
}

int breakBefore(
  String text,
  int place, {
  int atLeast = 160,
  int most = 900,
  int heading = 0,
}) {
  final from = place.clamp(0, text.length);
  int? best;
  var at = from;
  while (true) {
    final gap = at < 3 ? -1 : text.lastIndexOf('\n\n', at - 3);
    final start = gap < 0 ? 0 : gap + 2;
    if (from - start > most) return best ?? _sentence(text, from, atLeast);
    if (from - start >= atLeast || start == 0) {
      return start <= heading ? 0 : start;
    }
    (best, at) = (start, start);
  }
}

int _sentence(String text, int from, int atLeast) {
  final ends = RegExp(r'[.!?][”"’]?\s+').allMatches(text.substring(0, from));
  final starts = [for (final end in ends) end.end];
  return starts.lastWhere(
    (start) => from - start >= atLeast,
    orElse: () => from,
  );
}

enum AwayUnit { days, weeks, months, years }

({AwayUnit unit, int count}) awayFor(Duration away) => switch (away.inDays) {
  < 14 => (unit: AwayUnit.days, count: away.inDays),
  < 61 => (unit: AwayUnit.weeks, count: away.inDays ~/ 7),
  < 365 => (
    unit: AwayUnit.months,
    count: (away.inDays / 30.4).round().clamp(2, 11),
  ),
  _ => (unit: AwayUnit.years, count: away.inDays ~/ 365),
};

class BookLine {
  const BookLine(
    this.words,
    this.chapter, {
    this.href = '',
    this.start = 0,
    this.end = 0,
  });
  final String words, href;
  final int? chapter;
  final int start, end;

  bool repeats(BookLine other) =>
      href == other.href &&
      start < other.end &&
      other.start < end &&
      (_plain.contains(other._plain) || other._plain.contains(_plain));

  String get _plain => words.replaceAll(RegExp(r'\s+'), ' ').trim();
}

class CatchUpItem {
  const CatchUpItem(this.words, this.from, {this.name = ''});
  final String name, words;
  final BookLine from;
}

class CatchUpNote {
  const CatchUpNote(this.words, this.from);
  final String words;
  final BookLine from;
}

typedef NamedChapter = ({int number, String title});

class CatchUp {
  const CatchUp({
    this.chapter,
    this.lastLines,
    this.short = '',
    this.now,
    this.open = const [],
    this.present = const [],
    this.path = const [],
    this.marked = const [],
    this.notes = const [],
    this.chapters = const [],
    this.ideas = false,
  });
  final int? chapter;
  final String short;
  final CatchUpItem? now;
  final BookLine? lastLines;
  final List<CatchUpItem> open, present, path;
  final List<BookLine> marked;
  final List<CatchUpNote> notes;
  final List<NamedChapter> chapters;
  final bool ideas;

  List<BookLine> get lastMarks => [
    if (lastLines case final last?)
      for (final line in marked)
        if (line.repeats(last)) line,
  ];
  List<BookLine> get otherMarks => switch (lastLines) {
    final last? => [
      for (final line in marked)
        if (!line.repeats(last)) line,
    ],
    null => marked,
  };

  bool get written => now != null;
  bool get empty =>
      !written &&
      lastLines == null &&
      marked.isEmpty &&
      notes.isEmpty &&
      chapters.isEmpty;
}
