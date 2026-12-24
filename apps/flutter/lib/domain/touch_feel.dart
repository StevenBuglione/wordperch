enum TouchFeel {
  selection,
  press,
  open,
  set,
  limit,
  success,
  warning;

  static TouchFeel at(num next, {required num low, required num high}) =>
      next <= low || next >= high ? limit : selection;
}

class FeelTurns {
  FeelTurns({int Function()? clock}) : _clock = clock ?? _elapsed;

  static final _watch = Stopwatch()..start();
  static int _elapsed() => _watch.elapsedMilliseconds;
  static const quiet = 32;

  final int Function() _clock;
  TouchFeel? _waiting, _last;
  int? _played;

  bool ask(TouchFeel feel) {
    final played = _played;
    if (played != null &&
        _clock() - played < quiet &&
        feel.index <= _last!.index) {
      return false;
    }
    final waiting = _waiting;
    if (waiting == null || feel.index > waiting.index) _waiting = feel;
    return waiting == null;
  }

  TouchFeel? take() {
    final feel = _waiting;
    _waiting = null;
    if (feel != null) {
      _last = feel;
      _played = _clock();
    }
    return feel;
  }
}
