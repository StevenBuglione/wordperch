import 'package:material_ui/material_ui.dart';

import 'access_scope.dart';
import 'adaptive.dart';
import 'glass_surface.dart';
import 'haptics.dart';
import 'hold_slide.dart';
import 'motion.dart';
import 'tokens.dart';
import 'tones.dart';

class Press extends StatefulWidget {
  const Press(
    this.name,
    this.run,
    this.child, {
    super.key,
    this.first = false,
    this.onLongPress,
    this.held,
    this.radius = 100,
    this.focusNode,
    this.focusChanged,
    this.solidFocus = false,
    this.grow = true,
    this.pointerFeedback = true,
    this.feel = false,
  });
  final String name;
  final Widget child;
  final VoidCallback run;
  final VoidCallback? onLongPress, held;
  final FocusNode? focusNode;
  final ValueChanged<bool>? focusChanged;
  final bool solidFocus;
  final bool grow;
  final bool pointerFeedback;
  final bool feel;
  final double radius;
  final bool first;
  @override
  State<Press> createState() => _PressState();
}

class _PressState extends State<Press> {
  bool focus = false, over = false, down = false;
  bool _focused = false;
  HoldSlide? _slide;
  int? _pointer;

  void _hold(LongPressStartDetails touch) {
    final pointer = _pointer;
    if (pointer != null) HoldSlide.keepTouch(context, pointer);
    _slide = HoldSlide(context, touch.globalPosition);
    widget.onLongPress?.call();
  }

  void _letGo(Offset finger) {
    _slide?.release(finger);
    _slide = null;
  }

  @override
  void dispose() {
    _slide?.cancel();
    super.dispose();
  }

  Object? _activate(Intent _) {
    widget.run();
    return null;
  }

  void _tapped() {
    if (widget.feel && displayOf(context).mobile) Haptics.press();
    widget.run();
  }

  @override
  Widget build(BuildContext context) {
    final tv = televisionOf(context);
    final holds = widget.onLongPress != null;
    final onGlass = displayOf(context).mobile && OnGlass.of(context);
    return Semantics(
      button: true,
      label: widget.name,
      excludeSemantics: true,
      onTap: widget.run,
      onLongPress: widget.onLongPress ?? widget.held,
      child: FocusableActionDetector(
        focusNode: widget.focusNode,
        autofocus: widget.first,
        mouseCursor: SystemMouseCursors.click,
        onShowFocusHighlight: (v) {
          if (!tv) setState(() => focus = v);
        },
        onFocusChange: (v) {
          if (tv && mounted) setState(() => focus = v);
          _focused = v;
          widget.focusChanged?.call(v);
          if (v) {
            WidgetsBinding.instance.addPostFrameCallback((_) {
              if (!mounted || !_focused) return;
              final target = context.findRenderObject();
              if (target is! RenderBox || !target.attached || !target.hasSize) {
                return;
              }
              Scrollable.ensureVisible(
                context,
                alignmentPolicy: ScrollPositionAlignmentPolicy.keepVisibleAtEnd,
                duration: motion(context, UiMotion.focusScroll),
              );
            });
            WidgetsBinding.instance.ensureVisualUpdate();
          }
        },
        onShowHoverHighlight: (v) => setState(() => over = v),
        actions: {
          ActivateIntent: CallbackAction<ActivateIntent>(onInvoke: _activate),
          ButtonActivateIntent: CallbackAction<ButtonActivateIntent>(
            onInvoke: _activate,
          ),
        },
        child: Listener(
          onPointerDown: holds ? (touch) => _pointer = touch.pointer : null,
          onPointerCancel: holds ? (_) => _slide?.cancel() : null,
          child: GestureDetector(
            onTap: _tapped,
            onLongPressStart: holds ? _hold : null,
            onLongPressMoveUpdate: holds
                ? (touch) => _slide?.move(touch.globalPosition)
                : null,
            onLongPressEnd: holds
                ? (touch) => _letGo(touch.globalPosition)
                : null,
            behavior: HitTestBehavior.opaque,
            onTapDown: (_) => setState(() => down = true),
            onTapCancel: () => setState(() => down = false),
            onTapUp: (_) => setState(() => down = false),
            child: AnimatedScale(
              scale: down && widget.pointerFeedback && !onGlass
                  ? UiScale.pressed
                  : focus && tv && widget.grow
                  ? UiScale.focused
                  : over && widget.grow && widget.pointerFeedback
                  ? UiScale.hovered
                  : 1,
              curve: curve,
              duration: motion(context, UiMotion.press),
              child: DecoratedBox(
                position: DecorationPosition.foreground,
                decoration: BoxDecoration(
                  color: over && widget.pointerFeedback
                      ? const Color(0x11ffffff)
                      : null,
                  borderRadius: BorderRadius.circular(widget.radius),
                  border:
                      focus &&
                          (!widget.solidFocus ||
                              AccessScope.of(context)?.boldRing == true)
                      ? Border.all(
                          color: Tones.of(context).accent,
                          width: AccessScope.of(context)?.boldRing == true
                              ? (tv ? 5 : 4)
                              : tv && widget.grow
                              ? 4
                              : 2,
                        )
                      : null,
                ),
                child: widget.child,
              ),
            ),
          ),
        ),
      ),
    );
  }
}
