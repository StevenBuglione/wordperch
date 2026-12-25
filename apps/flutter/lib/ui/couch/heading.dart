import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

abstract interface class Nudged {
  void nudge(Offset way);
}

abstract final class Heading {
  static int _stages = 0, _step = 0;
  static Offset _way = Offset.zero;
  static final _since = Stopwatch()..start();
  static Nudged? standing;

  static Offset get way =>
      _since.elapsedMilliseconds < 500 ? _way : Offset.zero;

  static void begin() {
    if (_stages++ == 0) HardwareKeyboard.instance.addHandler(_pressed);
  }

  static void end() {
    if (--_stages > 0) return;
    HardwareKeyboard.instance.removeHandler(_pressed);
    standing = null;
  }

  static void used() => _step++;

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
    if (event is! KeyDownEvent) return false;
    final step = ++_step, before = standing;
    final focus = FocusManager.instance.primaryFocus;
    if (before == null) return false;
    WidgetsBinding.instance
      ..addPostFrameCallback((_) {
        if (step != _step || standing != before) return;
        if (FocusManager.instance.primaryFocus != focus) return;
        before.nudge(way);
      })
      ..ensureVisualUpdate();
    return false;
  }
}
