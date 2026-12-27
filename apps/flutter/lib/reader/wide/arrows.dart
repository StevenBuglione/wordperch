import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

class ArrowReach extends StatelessWidget {
  const ArrowReach(this.child, {super.key});
  final Widget child;

  static final _ways = {
    LogicalKeyboardKey.arrowUp: TraversalDirection.up,
    LogicalKeyboardKey.arrowDown: TraversalDirection.down,
    LogicalKeyboardKey.arrowLeft: TraversalDirection.left,
    LogicalKeyboardKey.arrowRight: TraversalDirection.right,
  };

  static bool writing(BuildContext? at) =>
      at != null &&
      (at is StatefulElement && at.state is EditableTextState ||
          at.findAncestorStateOfType<EditableTextState>() != null);

  KeyEventResult _press(FocusNode _, KeyEvent event) {
    final way = _ways[event.logicalKey];
    if (way == null || event is KeyUpEvent) return KeyEventResult.ignored;
    final keys = HardwareKeyboard.instance;
    if (keys.isAltPressed ||
        keys.isControlPressed ||
        keys.isMetaPressed ||
        keys.isShiftPressed) {
      return KeyEventResult.ignored;
    }
    final now = FocusManager.instance.primaryFocus;
    final across =
        way == TraversalDirection.left || way == TraversalDirection.right;
    if (now == null || across && writing(now.context)) {
      return KeyEventResult.ignored;
    }
    return now.focusInDirection(way)
        ? KeyEventResult.handled
        : KeyEventResult.ignored;
  }

  @override
  Widget build(BuildContext context) => Focus(
    canRequestFocus: false,
    skipTraversal: true,
    includeSemantics: false,
    onKeyEvent: _press,
    child: child,
  );
}
