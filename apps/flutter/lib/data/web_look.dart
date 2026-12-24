import 'dart:js_interop';
import 'dart:js_interop_unsafe';

void wearLook(String mode) {
  if (globalContext.has('wordperchLook')) {
    globalContext.callMethod('wordperchLook'.toJS, mode.toJS);
  }
}
