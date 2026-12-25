import 'dart:async';

import 'package:flutter/foundation.dart';

abstract class Workings extends ChangeNotifier {
  bool busy = false;
  Object? failure;
  bool _closed = false;
  bool get closed => _closed;

  @override
  void dispose() {
    _closed = true;
    super.dispose();
  }

  @protected
  void changed() {
    if (!_closed) notifyListeners();
  }

  void forget() {
    failure = null;
    changed();
  }

  Future<bool> run(Future<void> Function() step) async {
    if (busy || _closed) return false;
    busy = true;
    failure = null;
    changed();
    try {
      await step();
      return true;
    } on Object catch (error) {
      failure = error;
      return false;
    } finally {
      busy = false;
      changed();
    }
  }
}

abstract class Watch<T> extends Workings {
  Timer? _timer;
  int _turn = 0;
  T? facts;

  @protected
  Future<T> ask();

  @protected
  void arrived();

  @protected
  void missed(Object error);

  @protected
  Duration? get pause;

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  Future<void> look() async {
    if (busy || closed) return;
    _timer?.cancel();
    final turn = ++_turn;
    try {
      final found = await ask();
      if (closed || turn != _turn) return;
      _take(found);
    } on Object catch (error) {
      if (closed || turn != _turn) return;
      missed(error);
    }
    changed();
    _follow();
  }

  @protected
  Future<void> send(Future<T> Function() request) async {
    if (busy || closed) return;
    _timer?.cancel();
    _turn++;
    busy = true;
    changed();
    try {
      _take(await request());
    } finally {
      busy = false;
      changed();
      _follow();
    }
  }

  void _take(T found) {
    facts = found;
    failure = null;
    arrived();
  }

  void _follow() {
    _timer?.cancel();
    final next = pause;
    if (!closed && next != null) _timer = Timer(next, look);
  }
}
