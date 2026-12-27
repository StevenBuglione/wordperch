import 'dart:async';

import 'package:wordperch_playground/data/location.dart';

class SampleBrowser implements BrowserHistory {
  final entries = <(int, ReaderLocation)>[];
  int at = -1;
  HistoryEvent? _changed;

  ReaderLocation get place => entries[at].$2;

  @override
  void listen(HistoryEvent? change) => _changed = change;

  @override
  void replace(int depth, ReaderLocation location) {
    if (at < 0) {
      entries.add((depth, location));
      at = 0;
    }
    entries[at] = (depth, location);
  }

  @override
  void push(int depth, ReaderLocation location) {
    entries
      ..removeRange(at + 1, entries.length)
      ..add((depth, location));
    at++;
  }

  void ask(ReaderLocation location) {
    entries
      ..removeRange(at + 1, entries.length)
      ..add((0, location));
    at++;
    _changed?.call(null, location);
  }

  void swiped(int steps) => _go(steps, shown: true);

  @override
  void go(int steps) => _go(steps);

  void _go(int steps, {bool shown = false}) {
    at += steps;
    final (depth, location) = entries[at];
    scheduleMicrotask(() => _changed?.call(depth, location, shown: shown));
  }
}
