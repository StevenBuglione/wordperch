import 'dart:async';

typedef _Wish<T> = ({Future<T> Function() fetch, Completer<T> done});

class CoverLine<T> {
  CoverLine({this.most = 6, Duration Function()? clock})
    : _clock = clock ?? _running();
  final int most;
  final Duration Function() _clock;

  static Duration Function() _running() {
    final watch = Stopwatch()..start();
    return () => watch.elapsed;
  }

  static const together = Duration(milliseconds: 60);

  final _screens = <List<_Wish<T>>>[];
  List<_Wish<T>>? _newest;
  Duration _began = Duration.zero;
  int _busy = 0;

  Future<T> ask(Future<T> Function() fetch) {
    final now = _clock();
    if (_screens.isEmpty ||
        !identical(_screens.last, _newest) ||
        now - _began > together) {
      _began = now;
      _screens.add(_newest = []);
    }
    final wish = (fetch: fetch, done: Completer<T>());
    _screens.last.add(wish);
    _next();
    return wish.done.future;
  }

  void _next() {
    while (_busy < most && _screens.isNotEmpty) {
      final screen = _screens.last;
      final wish = screen.removeAt(0);
      if (screen.isEmpty) _screens.removeLast();
      unawaited(_run(wish));
    }
  }

  Future<void> _run(_Wish<T> wish) async {
    _busy++;
    try {
      wish.done.complete(await wish.fetch());
    } on Object catch (error, trace) {
      wish.done.completeError(error, trace);
    } finally {
      _busy--;
      _next();
    }
  }
}
