import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/scheduler.dart';

import '../../domain/letter_steps.dart';

abstract interface class LetterGrid {
  LetterSteps? get letters;
  int get at;
  void pass(int index);
  void land();
}

class LetterRun {
  static const rows = Duration(seconds: 1);
  static const each = Duration(milliseconds: 250);
  static const lingers = Duration(milliseconds: 500);
  static const _silence = 3;

  final letter = ValueNotifier<String?>(null);
  final passing = ValueNotifier(false);
  Timer? _start, _pace, _gone;
  LetterGrid? _grid;
  int _missed = 0;
  bool _down = true, _held = false, _closed = false;

  void press(LetterGrid grid, {required bool down}) {
    release();
    if (!(grid.letters?.useful ?? false)) return;
    _grid = grid;
    _down = down;
    _held = false;
    _start = Timer(rows, _begin);
  }

  void again(LetterGrid grid, {required bool down}) {
    if (_grid != grid || _down != down) press(grid, down: down);
    _held = true;
  }

  void _begin() {
    final grid = _grid;
    if (!_held || grid == null) return;
    if (grid.letters?.next(grid.at, down: _down) == null) return;
    _gone?.cancel();
    passing.value = true;
    _step();
  }

  void _onceDrawn() => SchedulerBinding.instance
    ..addPostFrameCallback((_) {
      if (passing.value && !_closed) _wait();
    })
    ..ensureVisualUpdate();

  void _wait() {
    _pace?.cancel();
    _pace = Timer(each, () {
      if (_held) return _step();
      ++_missed < _silence ? _wait() : release();
    });
  }

  void _step() {
    _held = false;
    _missed = 0;
    final grid = _grid;
    final stop = grid?.letters?.next(grid.at, down: _down);
    if (grid == null) return;
    if (stop == null) return _wait();
    letter.value = stop.letter;
    grid.pass(stop.at);
    _onceDrawn();
  }

  void release() {
    _start?.cancel();
    _pace?.cancel();
    final grid = _grid;
    _grid = null;
    if (!passing.value) return;
    passing.value = false;
    grid?.land();
    _fade();
  }

  bool jump(LetterGrid grid, {required bool down}) {
    release();
    final steps = grid.letters;
    if (steps == null || !steps.useful) return false;
    final stop = steps.next(grid.at, down: down);
    if (stop == null) return true;
    letter.value = stop.letter;
    grid
      ..pass(stop.at)
      ..land();
    _fade();
    return true;
  }

  void _fade() {
    _gone?.cancel();
    _gone = Timer(lingers, () => letter.value = null);
  }

  void leave(LetterGrid grid) {
    if (_grid != grid) return;
    _start?.cancel();
    _pace?.cancel();
    _grid = null;
    scheduleMicrotask(() {
      if (_closed || _grid != null) return;
      passing.value = false;
      letter.value = null;
    });
  }

  void dispose() {
    _closed = true;
    _start?.cancel();
    _pace?.cancel();
    _gone?.cancel();
    letter.dispose();
    passing.dispose();
  }
}
