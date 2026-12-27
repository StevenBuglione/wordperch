import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../adaptive.dart';
import '../tokens.dart';
import '../tones.dart';
import 'look.dart';

class StageKeys extends StatefulWidget {
  const StageKeys({
    required this.child,
    this.press,
    this.turn,
    this.radius = UiCorner.cell,
    this.room = 0,
    super.key,
  });
  static const aroundName = 8.0;
  final VoidCallback? press;
  final ValueChanged<int>? turn;
  final double radius, room;
  final Widget child;

  @override
  State<StageKeys> createState() => _StageKeysState();
}

class _StageKeysState extends State<StageKeys> {
  static const _line = 2.0;
  bool lit = false;

  void _focused(bool on) {
    final next =
        on &&
        FocusManager.instance.highlightMode == FocusHighlightMode.traditional;
    if (next != lit) setState(() => lit = next);
  }

  KeyEventResult _key(FocusNode _, KeyEvent event) {
    final way = switch (event.logicalKey) {
      LogicalKeyboardKey.arrowRight || LogicalKeyboardKey.arrowUp => 1,
      LogicalKeyboardKey.arrowLeft || LogicalKeyboardKey.arrowDown => -1,
      _ => 0,
    };
    if (way != 0 && widget.turn != null) {
      if (event is KeyDownEvent) widget.turn!(way);
      return KeyEventResult.handled;
    }
    final presses =
        event.logicalKey == LogicalKeyboardKey.enter ||
        event.logicalKey == LogicalKeyboardKey.numpadEnter ||
        event.logicalKey == LogicalKeyboardKey.space;
    if (!presses || widget.press == null) return KeyEventResult.ignored;
    if (event is KeyDownEvent) widget.press!();
    return KeyEventResult.handled;
  }

  @override
  Widget build(BuildContext context) {
    final reached =
        StageScope.of(context).live &&
        !televisionOf(context) &&
        (widget.press != null || widget.turn != null);
    return Focus(
      canRequestFocus: reached,
      skipTraversal: !reached,
      includeSemantics: reached,
      onFocusChange: _focused,
      onKeyEvent: _key,
      child: DecoratedBox(
        position: DecorationPosition.foreground,
        decoration: BoxDecoration(
          borderRadius: BorderRadius.circular(widget.radius),
          border: lit && reached
              ? Border.all(
                  color: Tones.of(context).accent,
                  width: _line,
                  strokeAlign: BorderSide.strokeAlignInside + widget.room,
                )
              : null,
        ),
        child: widget.child,
      ),
    );
  }
}
