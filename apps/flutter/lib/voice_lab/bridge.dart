import 'dart:js_interop';
import 'package:web/web.dart' as web;

@JS('wpVoice')
external MediaBridge? get _bridge;

extension type MediaBridge._(JSObject _) implements JSObject {
  external String get book;
  external String get origin;
  external String get source;
  external String get estimate;
  external bool get stopped;
  external void observe(JSFunction listener);
  external void detach();
  external void connect();
  external void close();
  external bool start(JSFunction check, JSFunction listener, bool spoken);
  external void permitted();
  external void saved();

  bool get eligible =>
      web.window == web.window.top &&
      Uri.base.origin == origin &&
      Uri.base.host == '127.0.0.1' &&
      web.window.location.pathname == '/reader/';
}

MediaBridge checkedBridge() {
  final value = _bridge;
  if (value == null ||
      !value.eligible ||
      !RegExp(r'^[0-9a-f-]{36}$').hasMatch(value.book) ||
      !{'offline', 'sample', 'mic'}.contains(value.source)) {
    throw StateError('Use the isolated voice launcher.');
  }
  return value;
}
