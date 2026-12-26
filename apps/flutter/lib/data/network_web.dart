import 'dart:js_interop';
import 'dart:js_interop_unsafe';

import 'package:web/web.dart' as web;

import 'network.dart';

Network create() => const _BrowserNetwork();

class _BrowserNetwork implements Network {
  const _BrowserNetwork();

  JSObject? get _connection => (web.window.navigator as JSObject)
      .getProperty<JSObject?>('connection'.toJS);

  @override
  Future<bool> unmetered() async {
    final connection = _connection;
    if (!web.window.navigator.onLine) return false;
    if (connection != null) {
      if (connection.getProperty<JSBoolean?>('saveData'.toJS)?.toDart == true) {
        return false;
      }
      final type = connection.getProperty<JSString?>('type'.toJS)?.toDart;
      if (type != null) return type == 'wifi' || type == 'ethernet';
    }
    return web.window.navigator.maxTouchPoints == 0;
  }

  @override
  void Function() listen(void Function() changed) {
    final heard = ((web.Event _) => changed()).toJS;
    final connection = _connection as web.EventTarget?;
    web.window.addEventListener('online', heard);
    connection?.addEventListener('change', heard);
    return () {
      web.window.removeEventListener('online', heard);
      connection?.removeEventListener('change', heard);
    };
  }
}
