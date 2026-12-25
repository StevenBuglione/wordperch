import 'dart:math' as math;

typedef PageAsk = ({int? at, String? cursor});

class PlacedPages<T> {
  PlacedPages(this.id);

  final String Function(T) id;
  final _runs = <_Run<T>>[];
  final _ids = <String>{};
  int? total;
  bool placed = false;
  bool _ended = false;
  int _size = 1;

  static const _above = 12;

  int get held => _runs.fold(0, (sum, run) => sum + run.items.length);
  bool get isEmpty => held == 0;
  bool get ended => _ended;
  int get count => _ended && !placed ? held : total ?? held;

  _Run<T>? _around(int index) {
    for (final run in _runs) {
      if (index >= run.start && index < run.end) return run;
    }
    return null;
  }

  T? at(int index) => switch (_around(index)) {
    final run? => run.items[index - run.start],
    null => null,
  };

  int _endBefore(int index) => _runs
      .where((run) => run.end <= index)
      .fold(0, (end, run) => math.max(end, run.end));

  PageAsk? wants(int here, {required int ahead, int behind = 0}) {
    if (_runs.isEmpty && !_ended) return (at: null, cursor: null);
    if (!placed) {
      return _ended || held >= here + ahead
          ? null
          : (at: null, cursor: _runs.first.cursor);
    }
    final all = total ?? 0;
    final last = math.min(all, here + ahead);
    for (var i = math.min(here, all); i < last;) {
      final run = _around(i);
      if (run == null) return _onwards(i);
      i = run.end;
    }
    for (var i = math.min(here, all) - 1; i >= math.max(0, here - behind);) {
      final run = _around(i);
      if (run == null) {
        return (at: math.max(i - _size + 1, _endBefore(i)), cursor: null);
      }
      i = run.start - 1;
    }
    return null;
  }

  PageAsk _onwards(int missing) {
    for (final run in _runs) {
      if (run.end == missing && run.cursor != null) {
        return (at: missing, cursor: run.cursor);
      }
    }
    return (at: math.max(missing - _above, _endBefore(missing)), cursor: null);
  }

  void put(PageAsk ask, List<T> items, String? cursor) {
    _size = math.max(_size, items.length);
    placed ? _place(ask.at ?? 0, items, cursor) : _append(ask, items, cursor);
  }

  void _append(PageAsk ask, List<T> items, String? cursor) {
    if (_runs.isEmpty) _runs.add(_Run(0));
    _runs.first
      ..items.addAll(items.where((item) => _ids.add(id(item))))
      ..cursor = cursor;
    _ended = items.isEmpty || cursor == null || cursor == ask.cursor;
  }

  void _place(int at, List<T> items, String? cursor) {
    if (items.isEmpty) return _endsAt(at);
    var run = _runs.where((run) => run.end == at).firstOrNull;
    if (run == null) {
      run = _Run(at);
      final next = _runs.indexWhere((other) => other.start >= at);
      _runs.insert(next < 0 ? _runs.length : next, run);
    }
    run
      ..items.addAll(items)
      ..cursor = cursor;
    if (cursor != null) return _join(run);
    _runs.length = _runs.indexOf(run) + 1;
    _endsAt(run.end);
  }

  void _endsAt(int end) {
    total = end;
    _ended = true;
    _runs.removeWhere((run) => run.start >= end);
  }

  void _join(_Run<T> run) {
    final after = _runs.indexOf(run) + 1;
    while (after < _runs.length && _runs[after].start <= run.end) {
      final next = _runs.removeAt(after);
      if (next.end <= run.end) continue;
      run
        ..items.addAll(next.items.skip(run.end - next.start))
        ..cursor = next.cursor;
    }
  }
}

class _Run<T> {
  _Run(this.start);
  final int start;
  final items = <T>[];
  String? cursor;
  int get end => start + items.length;
}
