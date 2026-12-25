import 'dart:async';

import 'package:flutter/services.dart';

class HeldKey {
  Timer? _rest;
  int _count = 0;

  static const _quickens = 8;

  int get reach => 1 + (_count ~/ _quickens).clamp(0, 3);
  bool get held => _count > 0;

  bool takes(KeyEvent event, Duration every) {
    if (event is! KeyRepeatEvent) {
      _count = 0;
    } else if (_rest?.isActive ?? false) {
      return false;
    } else {
      _count++;
    }
    _rest?.cancel();
    _rest = Timer(every, () {});
    return true;
  }

  void dispose() => _rest?.cancel();
}
