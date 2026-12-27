import 'dart:async';

import 'package:flutter/foundation.dart';

import 'activity.dart';
import 'api.dart';
import 'discovery.dart';
import 'shelf_repository.dart';

class HomeRest extends ChangeNotifier {
  HomeRest(Api api, {this.offline = false})
    : _shelves = ShelfRepository(api),
      _activity = Activity(api);
  final ShelfRepository _shelves;
  final Activity _activity;
  final bool offline;

  int? _wpm;
  int _asked = 0;
  bool _closed = false;
  Map<String, BookRow>? _own;
  ReadingActivity? _week;

  Map<String, BookRow>? get own => offline ? null : _own;
  ReadingActivity? get week => offline ? null : _week;

  void pace(int wpm) {
    final before = _wpm;
    _wpm = wpm;
    if (before != null && before != wpm) unawaited(look());
  }

  Future<void> look() async {
    if (offline || _closed) return;
    final asked = ++_asked;
    final (own, week) = await (
      _shelves
          .homeRows(_wpm ?? 250)
          .then<Map<String, BookRow>?>((rows) => rows, onError: (_) => null),
      _activity.read().then<ReadingActivity?>(
        (read) => read,
        onError: (_) => null,
      ),
    ).wait;
    if (_closed || asked != _asked) return;
    _own = own ?? _own;
    _week = week ?? _week;
    notifyListeners();
  }

  @override
  void dispose() {
    _closed = true;
    super.dispose();
  }
}
