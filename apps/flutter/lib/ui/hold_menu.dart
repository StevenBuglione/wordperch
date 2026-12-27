import 'package:flutter/gestures.dart';
import 'package:flutter/widgets.dart';

import 'hold_slide.dart';

class HeldPress extends LongPressGestureRecognizer {
  HeldPress({super.duration, super.debugOwner});
  Duration? _pressed;
  bool _opened = false;

  @override
  void didExceedDeadline() {
    _opened = true;
    super.didExceedDeadline();
  }

  @override
  void handlePrimaryPointer(PointerEvent event) {
    if (event is PointerDownEvent) {
      _pressed = event.timeStamp;
      _opened = false;
    }
    if (event is PointerUpEvent &&
        !_opened &&
        state == GestureRecognizerState.possible) {
      if ((_pressed, deadline) case (
        final pressed?,
        final least?,
      ) when event.timeStamp - pressed >= least) {
        didExceedDeadline();
      }
    }
    super.handlePrimaryPointer(event);
  }
}

class HoldMenu extends StatefulWidget {
  const HoldMenu({
    required this.open,
    required this.child,
    this.after,
    super.key,
  });
  final VoidCallback? open;
  final Duration? after;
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
      child: RawGestureDetector(
        excludeFromSemantics: true,
        gestures: {
          if (holds)
            TapGestureRecognizer:
                GestureRecognizerFactoryWithHandlers<TapGestureRecognizer>(
                  () => TapGestureRecognizer(debugOwner: this),
                  (press) => press.onSecondaryTap = widget.open,
                ),
          if (holds)
            HeldPress: GestureRecognizerFactoryWithHandlers<HeldPress>(
              () => HeldPress(duration: widget.after, debugOwner: this),
              (press) => press
                ..onLongPressStart = _hold
                ..onLongPressMoveUpdate = ((touch) =>
                    _slide?.move(touch.globalPosition))
                ..onLongPressEnd = _letGo
                ..gestureSettings = MediaQuery.maybeGestureSettingsOf(context),
            ),
        },
        child: widget.child,
      ),
    );
  }
}
