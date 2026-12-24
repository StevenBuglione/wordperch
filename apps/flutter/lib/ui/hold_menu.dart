import 'package:flutter/widgets.dart';

import 'hold_slide.dart';

class HoldMenu extends StatefulWidget {
  const HoldMenu({required this.open, required this.child, super.key});
  final VoidCallback? open;
  final Widget child;

  @override
  State<HoldMenu> createState() => _HoldMenuState();
}

class _HoldMenuState extends State<HoldMenu> {
  HoldSlide? _slide;
  int? _pointer;

  void _hold(LongPressStartDetails touch) {
    final pointer = _pointer;
    if (pointer != null) HoldSlide.keepTouch(context, pointer);
    _slide = HoldSlide(context, touch.globalPosition);
    widget.open?.call();
  }

  void _letGo(LongPressEndDetails touch) {
    _slide?.release(touch.globalPosition);
    _slide = null;
  }

  @override
  void dispose() {
    _slide?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final holds = widget.open != null;
    return Listener(
      onPointerDown: holds ? (touch) => _pointer = touch.pointer : null,
      onPointerCancel: holds ? (_) => _slide?.cancel() : null,
      child: GestureDetector(
        excludeFromSemantics: true,
        onLongPressStart: holds ? _hold : null,
        onLongPressMoveUpdate: holds
            ? (touch) => _slide?.move(touch.globalPosition)
            : null,
        onLongPressEnd: holds ? _letGo : null,
        child: widget.child,
      ),
    );
  }
}
