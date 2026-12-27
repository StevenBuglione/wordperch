import 'dart:js_interop';

extension type _Settled._(JSObject _) implements JSObject {
  external String? get timeZone;
}

@JS('Intl.DateTimeFormat')
extension type _Clock._(JSObject _) implements JSObject {
  external _Clock();
  external _Settled resolvedOptions();
}

Future<String?> zoneName() async => _Clock().resolvedOptions().timeZone;
