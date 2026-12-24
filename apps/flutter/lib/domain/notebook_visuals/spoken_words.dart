import 'dart:math' as math;

class WordAt {
  const WordAt(this.text, this.start, this.end);
  final String text;
  final int start, end;
}

final _pieces = RegExp(
  r'[\u3040-\u30ff\u3400-\u4dbf\u4e00-\u9fff]|[^\s\u3040-\u30ff\u3400-\u4dbf\u4e00-\u9fff]+',
);
final _trim = RegExp(r'[^\p{L}\p{N}]+', unicode: true);

List<WordAt> wordsIn(String text) => [
  for (final match in _pieces.allMatches(text))
    WordAt(match[0]!, match.start, match.end),
];

String _bare(String word) => word.toLowerCase().replaceAll(_trim, '');

typedef WordFlight = ({int word, int said, double start});
typedef WordInk = ({int word, double start, double lasting});

class SpokenScore {
  const SpokenScore._(
    this.said,
    this.note,
    this.flights,
    this.inked,
    this.length,
  );

  factory SpokenScore.of(String saidText, String noteText) {
    final said = wordsIn(saidText), note = wordsIn(noteText);
    final pairs = _shared(
      [for (final word in said) _bare(word.text)],
      [for (final word in note) _bare(word.text)],
    );
    final stagger = math.min(.042, 1.0 / math.max(1, pairs.length));
    final flights = [
      for (final (i, (from, to)) in pairs.indexed)
        (word: to, said: from, start: opening * .55 + i * stagger),
    ];
    final landed = flights.isEmpty ? opening * .7 : flights.last.start + fly;
    final flown = {for (final (_, to) in pairs) to};
    final rest = [
      for (var i = 0; i < note.length; i++)
        if (!flown.contains(i)) i,
    ];
    final wanted = [
      for (final i in rest) .085 + .009 * note[i].text.length.clamp(1, 14),
    ];
    final total = wanted.fold(0.0, (sum, each) => sum + each);
    final quick = total > 1.5 ? 1.5 / total : 1.0;
    var at = math.max(opening * .7, landed - .22);
    final inked = [
      for (final (i, word) in rest.indexed)
        (
          word: word,
          start: (at += wanted[i] * quick) - wanted[i] * quick,
          lasting: .24,
        ),
    ];
    return SpokenScore._(
      said,
      note,
      flights,
      inked,
      math.max(landed, inked.isEmpty ? 0 : inked.last.start + .24) + .12,
    );
  }

  static const opening = .48, fly = .95;

  final List<WordAt> said, note;
  final List<WordFlight> flights;
  final List<WordInk> inked;
  final double length;

  Set<int> get unused {
    final used = {for (final flight in flights) flight.said};
    return {
      for (var i = 0; i < said.length; i++)
        if (!used.contains(i)) i,
    };
  }
}

List<(int, int)> _shared(List<String> a, List<String> b) {
  final best = List.generate(a.length + 1, (_) => List.filled(b.length + 1, 0));
  for (var i = a.length - 1; i >= 0; i--) {
    for (var j = b.length - 1; j >= 0; j--) {
      best[i][j] = a[i].isNotEmpty && a[i] == b[j]
          ? best[i + 1][j + 1] + 1
          : math.max(best[i + 1][j], best[i][j + 1]);
    }
  }
  final pairs = <(int, int)>[];
  var i = 0, j = 0;
  while (i < a.length && j < b.length) {
    if (a[i].isNotEmpty &&
        a[i] == b[j] &&
        best[i][j] == best[i + 1][j + 1] + 1) {
      pairs.add((i++, j++));
    } else if (best[i + 1][j] >= best[i][j + 1]) {
      i++;
    } else {
      j++;
    }
  }
  return pairs;
}
