import 'package:flutter/services.dart';

abstract final class Heading {
  static int _stages = 0;
  static Offset _way = Offset.zero;
  static final _since = Stopwatch()..start();

  static Offset get way =>
      _since.elapsedMilliseconds < 500 ? _way : Offset.zero;

  static void begin() {
    if (_stages++ == 0) HardwareKeyboard.instance.addHandler(_pressed);
  }

  static void end() {
    if (--_stages > 0) return;
    HardwareKeyboard.instance.removeHandler(_pressed);
  }

  static bool _pressed(KeyEvent event) {
    if (event is KeyUpEvent) return false;
    final way = switch (event.logicalKey) {
      LogicalKeyboardKey.arrowLeft => const Offset(-1, 0),
      LogicalKeyboardKey.arrowRight => const Offset(1, 0),
      LogicalKeyboardKey.arrowUp => const Offset(0, -1),
      LogicalKeyboardKey.arrowDown => const Offset(0, 1),
      _ => null,
    };
    if (way == null) return false;
    _way = way;
    _since.reset();
    return false;
  }
}
