typedef LetterStop = ({String letter, int at});

class LetterSteps {
  LetterSteps(List<LetterStop> stops)
    : stops = [
        for (final (i, stop) in stops.indexed)
          if (i == 0 || stop.letter != stops[i - 1].letter) stop,
      ];

  LetterSteps.of(Iterable<String> letters)
    : this([
        for (final (i, letter) in letters.indexed) (letter: letter, at: i),
      ]);
  final List<LetterStop> stops;

  bool get useful => stops.length > 1;

  LetterStop? next(int index, {required bool down}) {
    final here = stops.lastIndexWhere((stop) => stop.at <= index);
    final to = down ? here + 1 : here - 1;
    return to < 0 || to >= stops.length ? null : stops[to];
  }
}
