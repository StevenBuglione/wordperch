import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart';

class GuestPause {
  GuestPause({required this.waits, required this.goOn, required this.rest}) {
    _idle();
  }
  final bool Function() waits;
  final VoidCallback goOn, rest;

  static const quiet = Duration(minutes: 5), shown = 10;

  final left = ValueNotifier<int?>(null);
  Timer? _resting, _tick;
  String? _answer;
  bool _stays = false;
  int _seconds = 0;

  static int readingTime(String answer) {
    final words = answer.trim().split(RegExp(r'\s+')).length;
    return math.min(90, math.max(10, 6 + (words * .38).round()));
  }

  void _idle() {
    _resting?.cancel();
    _resting = Timer(quiet, rest);
  }

  void _halt() {
    _tick?.cancel();
    _tick = null;
    left.value = null;
  }

  void fresh() {
    _stays = false;
    _answer = null;
    _halt();
    _idle();
  }

  void stay() {
    _stays = true;
    _halt();
    _idle();
  }

  void answered(String? answer) {
    if (answer == _answer) return;
    _answer = answer;
    _halt();
    _idle();
    if (answer == null || _stays || !waits()) return;
    _seconds = readingTime(answer);
    _tick = Timer.periodic(const Duration(seconds: 1), (_) {
      _seconds--;
      if (_seconds <= 0) {
        _halt();
        return waits() ? goOn() : null;
      }
      left.value = _seconds <= shown ? _seconds : null;
    });
  }

  void dispose() {
    _resting?.cancel();
    _tick?.cancel();
    left.dispose();
  }
}
