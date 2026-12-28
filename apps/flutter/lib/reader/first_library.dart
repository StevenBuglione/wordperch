import 'dart:async';

import '../data/api.dart';
import '../data/catalog.dart';
import 'tv_watch.dart';

class FirstLibrary {
  FirstLibrary(
    this._news, {
    required Future<ReaderIdentity> Function() ask,
    required bool Function() busy,
    required void Function(ReaderIdentity reader) enter,
  }) : _ask = ask,
       _busy = busy,
       _enter = enter {
    _news
      ..known = (() => _mark)
      ..changed = _heard
      ..addListener(_waits);
  }

  static const patience = Duration(milliseconds: 1500);

  final TvWatch _news;
  final Future<ReaderIdentity> Function() _ask;
  final bool Function() _busy;
  final void Function(ReaderIdentity reader) _enter;
  String? _mark;
  Timer? _later;
  bool _asking = false, _closed = false;

  void _waits() {}

  void _heard(String mark) {
    if (mark == _mark || _later != null) return;
    _mark = mark;
    if (!_asking) unawaited(_look());
  }

  Future<void> _look() async {
    _asking = true;
    String? asked;
    try {
      do {
        asked = _mark;
        final reader = await _ask();
        if (_closed) return;
        if (reader.libraryAvailable) return _open(reader);
      } while (asked != _mark);
    } on ApiFailure {
      _mark = null;
    } finally {
      _asking = false;
    }
  }

  void _open(ReaderIdentity reader) {
    _later?.cancel();
    if (_closed) return;
    if (!_busy()) return _enter(reader);
    _later = Timer(patience, () => _open(reader));
  }

  void close() {
    _closed = true;
    _later?.cancel();
    _news.removeListener(_waits);
  }
}
