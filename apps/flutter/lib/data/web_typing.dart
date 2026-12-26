import 'dart:js_interop';
import 'dart:js_interop_unsafe';
import 'dart:ui';

typedef TakesText =
    bool Function(
      Offset middle, {
      required String before,
      required String text,
      required bool hidden,
    });

void handOverTyping(TakesText take) {
  globalContext['wordperchTyped'] =
      ((double x, double y, String before, String text, bool hidden) => take(
        Offset(x, y),
        before: before,
        text: text,
        hidden: hidden,
      )).toJS;
}
