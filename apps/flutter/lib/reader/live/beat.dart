import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/scheduler.dart';

class Beat {
  Beat(this._tick, this._pace);
  final bool Function(Duration since) _tick;
  final ValueGetter<int> _pace;
  static const _early = Duration(milliseconds: 6);
  Timer? _waiting;
  int? _frame;
  Duration? _last;
  bool _running = false, _moves = true;

  Duration get _step => Duration(microseconds: 1000000 ~/ _pace());

  void start() {
    if (_running) return;
    _running = _moves = true;
    _ask();
  }

  void _ask() =>
      _frame = SchedulerBinding.instance.scheduleFrameCallback((now) {
        _frame = null;
        final since = now - (_last ?? now);
        _last = now;
        _beat(since);
      });

  void _beat(Duration since) {
    if (!_running) return;
    _moves = _tick(since);
    if (!_running) return;
    if (_moves) {
      _waiting = Timer(_step - _early, _ask);
    } else {
      _last = null;
      final step = _step;
      _waiting = Timer(step, () => _beat(step));
    }
  }

  void stop() {
    _running = false;
    _last = null;
    _waiting?.cancel();
    if (_frame case final frame?) {
      SchedulerBinding.instance.cancelFrameCallbackWithId(frame);
    }
    _frame = null;
  }
}
