enum StageSource {
  quoted,
  known,
  reading,
  whatIf;

  static StageSource named(Object? name) => switch (name) {
    'quoted' => quoted,
    'known' => known,
    'whatif' => whatIf,
    _ => reading,
  };
}

class StageEvent {
  const StageEvent({
    required this.answer,
    required this.at,
    required this.surface,
    required this.plain,
    this.source = StageSource.reading,
    this.chapter,
    this.quote,
    this.place,
    this.sound,
    this.from,
    this.expected = false,
    this.failed = false,
    this.searching = false,
    this.looking,
    this.messages = const [],
  });

  factory StageEvent.fromJson(Map<String, Object?> wire) => StageEvent(
    answer: (wire['answer'] as num?)?.toInt() ?? 1,
    at: (wire['at'] as num?)?.toInt() ?? 0,
    surface: '${wire['surface']}',
    plain: wire['plain'] as String? ?? '',
    source: StageSource.named(wire['source']),
    chapter: (wire['chapter'] as num?)?.toInt(),
    quote: wire['quote'] as String?,
    place: switch (wire['place']) {
      {
        'href': final String href,
        'start': final num start,
        'end': final num end,
      } =>
        (href: href, start: start.toInt(), end: end.toInt()),
      _ => null,
    },
    sound: (wire['sound'] as num?)?.toInt(),
    from: wire['from'] as String?,
    expected: wire['expect'] == true,
    failed: wire['failed'] == true,
    searching: wire.containsKey('looking'),
    looking: switch (wire['looking']) {
      {'chapter': final num chapter} => chapter.toInt(),
      _ => null,
    },
    messages: [
      if (wire['messages'] case final List<Object?> rows)
        for (final row in rows)
          if (row is Map) row.cast<String, Object?>(),
    ],
  );

  Map<String, Object?> toKept({String? by}) => {
    'surface': surface,
    'plain': plain,
    'source': source == StageSource.whatIf ? 'whatif' : source.name,
    'chapter': ?chapter,
    'quote': ?quote,
    'by': ?by,
    'messages': messages,
  };

  final int answer, at;
  final String surface, plain;
  final StageSource source;
  final int? chapter;
  final String? quote, from;
  final StagePlace? place;
  final int? sound, looking;
  final bool expected, failed, searching;
  final List<Map<String, Object?>> messages;
}

typedef StageTouch = ({
  String surface,
  String thing,
  Object? value,
  String words,
});

typedef StagePlace = ({String href, int start, int end});
typedef StagePoint = ({int answer, int at, int sound, bool finished});

class StageReel {
  final _waiting = <StageEvent>[];
  final _shown = <int, (int, String)>{};
  int _latest = 0;

  bool get isEmpty => _waiting.isEmpty;

  bool awaits(int answer) => _waiting.any((event) => event.answer == answer);

  void add(StageEvent event) {
    if (event.answer < _latest) return;
    var place = _waiting.length;
    while (place > 0 && _after(_waiting[place - 1], event)) {
      place--;
    }
    _waiting.insert(place, event);
  }

  List<StageEvent> hear(StagePoint heard) {
    if (heard.answer > _latest) _latest = heard.answer;
    _waiting.removeWhere((event) => event.answer < _latest);
    final due = <StageEvent>[];
    final later = <StageEvent>[];
    for (final event in _waiting) {
      if (!_reached(event, heard)) {
        later.add(event);
        continue;
      }
      final (at, surface) = _shown[event.answer] ?? (-1, '');
      if (event.messages.isNotEmpty &&
          event.at < at &&
          event.surface != surface) {
        continue;
      }
      if (event.messages.isNotEmpty) {
        _shown[event.answer] = (event.at, event.surface);
      }
      due.add(event);
    }
    _waiting
      ..clear()
      ..addAll(later);
    return due;
  }

  void cut(int answer) =>
      _waiting.removeWhere((event) => event.answer == answer);

  static bool _reached(StageEvent event, StagePoint heard) =>
      event.answer == heard.answer &&
      (heard.finished ||
          event.at <= heard.at && (event.sound ?? 0) <= heard.sound);

  static bool _after(StageEvent a, StageEvent b) =>
      a.answer > b.answer || a.answer == b.answer && a.at > b.at;
}
