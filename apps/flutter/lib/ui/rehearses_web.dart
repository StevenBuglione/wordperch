import 'dart:js_interop';

@JS('wordperchWebKit')
external JSAny? get _webKit;

bool get rehearsesShaders => switch (_webKit) {
  final JSBoolean webKit => !webKit.toDart,
  _ => false,
};
