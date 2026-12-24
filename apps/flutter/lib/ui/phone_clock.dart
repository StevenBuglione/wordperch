import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

class PhoneClock {
  PhoneClock(this.returned);
  final VoidCallback returned;
  bool _hidden = false, _done = false;

  static final hidden = ValueNotifier(false);
  static bool canHide = !kIsWeb;

  void hide(bool next) {
    if (next == _hidden) return;
    _hidden = next;
    scheduleMicrotask(() => hidden.value = next);
    unawaited(SystemChrome.setSystemUIChangeCallback(next ? _changed : null));
    unawaited(
      SystemChrome.setEnabledSystemUIMode(
        SystemUiMode.manual,
        overlays: next
            ? const [SystemUiOverlay.bottom]
            : SystemUiOverlay.values,
      ),
    );
  }

  Future<void> _changed(bool visible) async {
    if (visible && _hidden && !_done) returned();
  }

  void dispose() {
    _done = true;
    hide(false);
  }
}
