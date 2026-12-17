import 'dart:js_interop';

@JS('wpSelect')
external set _select(JSFunction fn);
@JS('wpReport')
external void _report(JSString scene);
void connect(void Function(String, bool) select) {
  _select = select.toJS;
}

void report(String scene) => _report(scene.toJS);
