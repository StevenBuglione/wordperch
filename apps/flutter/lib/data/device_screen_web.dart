import 'dart:async';
import 'dart:js_interop';
import 'dart:js_interop_unsafe';

import 'package:web/web.dart' as web;

import 'device_screen.dart';

DeviceScreen create() => _BrowserScreen();

class _BrowserScreen implements DeviceScreen {
  _BrowserScreen() {
    web.document.addEventListener(
      'visibilitychange',
      ((web.Event _) => unawaited(_settle())).toJS,
    );
  }
  web.WakeLockSentinel? _held;
  bool _wanted = false, _asking = false, _again = false;

  @override
  Future<void> stayOn({required bool on}) {
    _wanted = on;
    return _settle();
  }

  @override
  Future<void> press(String key) async {}

  Future<void> _settle() async {
    _again = true;
    if (_asking) return;
    _asking = true;
    while (_again) {
      _again = false;
      try {
        await _follow();
      } on Object catch (_) {}
    }
    _asking = false;
  }

  Future<void> _follow() async {
    final held = _held;
    if (_wanted == (held?.released == false)) return;
    if (!_wanted) {
      _held = null;
      await held?.release().toDart;
    } else if ((web.window.navigator as JSObject).has('wakeLock')) {
      _held = await web.window.navigator.wakeLock.request('screen').toDart;
    }
  }
}
