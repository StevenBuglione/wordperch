import 'dart:js_interop';
import 'dart:js_interop_unsafe';
import 'dart:ui';

void wearLook(String mode) => _tell('wordperchLook', mode);

void wearPage(Color page) => _tell('wordperchPage', cssColor(page));

bool systemBlursTop() =>
    globalContext.has('wordperchBlurs') &&
    globalContext.callMethod<JSBoolean>('wordperchBlurs'.toJS).toDart;

String cssColor(Color color) =>
    '#${(color.toARGB32() & 0xffffff).toRadixString(16).padLeft(6, '0')}';

void _tell(String name, String value) {
  if (globalContext.has(name)) globalContext.callMethod(name.toJS, value.toJS);
}
