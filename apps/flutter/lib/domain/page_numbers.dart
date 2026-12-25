import 'dart:math' as math;

typedef BookPage = ({int section, int index});

class PageNumbers {
  PageNumbers({
    required this.lengths,
    required this.counts,
    required this.lettersPerPage,
  }) {
    var total = 0;
    for (var i = 0; i < lengths.length; i++) {
      _starts.add(total);
      total += pagesIn(i);
    }
    this.total = total;
  }

  final List<int> lengths;
  final Map<int, int> counts;
  final double lettersPerPage;
  final _starts = <int>[];
  late final int total;

  bool get exact => counts.length >= lengths.length;

  int pagesIn(int section) =>
      counts[section] ??
      math.max(1, (lengths[section] / lettersPerPage).ceil());

  int numberOf(BookPage place) =>
      _starts[place.section] +
      place.index.clamp(0, pagesIn(place.section) - 1) +
      1;

  BookPage at(int number) {
    final wanted = math.min(math.max(number, 1), math.max(1, total)) - 1;
    var section = _starts.lastIndexWhere((start) => start <= wanted);
    if (section < 0) section = 0;
    return (section: section, index: wanted - _starts[section]);
  }

  int firstOf(int section) => _starts[section] + 1;

  int leftIn(BookPage place) =>
      math.max(0, pagesIn(place.section) - 1 - place.index);

  int leftUntil(BookPage place, BookPage last) =>
      math.max(0, numberOf(last) - numberOf(place));

  BookPage lastBefore(int section) =>
      (section: section - 1, index: pagesIn(section - 1) - 1);

  int get shownTotal =>
      exact || total < 100 ? total : (total / 10).round() * 10;
}

class JumpBack {
  BookPage? _seen, _from;
  int _turns = 0;

  static const near = 2, forgets = 3;

  BookPage? get from => _from;

  void forget() {
    _seen = null;
    _from = null;
  }

  void lookAway() => _seen = null;

  void used() {
    _from = null;
    _seen = null;
  }

  void see(BookPage place, PageNumbers numbers) {
    final before = _seen;
    _seen = place;
    if (before == null || before == place) return;
    final moved = (numbers.numberOf(place) - numbers.numberOf(before)).abs();
    if (moved > near) {
      _from ??= before;
      _turns = 0;
      if (_from == place) _from = null;
      return;
    }
    if (_from == null) return;
    if (++_turns >= forgets || place == _from) _from = null;
  }
}
