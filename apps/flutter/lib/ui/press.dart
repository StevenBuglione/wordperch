import 'package:material_ui/material_ui.dart';

import 'access_scope.dart';
import 'adaptive.dart';
import 'couch/press.dart';
import 'couch/standing.dart';
import 'glass_surface.dart';
import 'haptics.dart';
import 'hold_menu.dart';
import 'menu_source.dart';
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
    this.holdAfter,
    this.radius = 100,
    this.focusNode,
    this.focusChanged,
    this.solidFocus = false,
    this.grow = true,
    this.pointerFeedback = true,
    this.feel = false,
    this.menu = false,
    this.look = FocusLook.fill,
    this.beyond = EdgeInsets.zero,
  });
  final String name;
  final Widget child;
  final VoidCallback run;
  final VoidCallback? onLongPress, held;
  final Duration? holdAfter;
  final FocusNode? focusNode;
  final ValueChanged<bool>? focusChanged;
  final bool solidFocus;
  final bool grow;
  final bool pointerFeedback;
  final bool feel, menu;
  final double radius;
  final bool first;
  final FocusLook look;
  final EdgeInsets beyond;
  @override
  State<Press> createState() => _PressState();
}

class _PressState extends State<Press> {
  bool focus = false, over = false, down = false;
  bool _focused = false;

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
    if (televisionOf(context)) {
      return CouchPress(
        widget.name,
        widget.run,
        widget.child,
        look: widget.solidFocus ? FocusLook.own : widget.look,
        hold: widget.onLongPress ?? widget.held,
        focusNode: widget.focusNode,
        focusChanged: widget.focusChanged,
        first: widget.first,
        grow: widget.grow,
        radius: widget.radius,
        beyond: widget.beyond,
      );
    }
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
          setState(() => focus = v);
        },
        onFocusChange: (v) {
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
        child: HoldMenu(
          open: widget.onLongPress ?? (widget.menu ? widget.run : null),
          after: widget.holdAfter,
          child: GestureDetector(
            onTap: _tapped,
            behavior: HitTestBehavior.opaque,
            onTapDown: (_) => setState(() => down = true),
            onTapCancel: () => setState(() => down = false),
            onTapUp: (_) => setState(() => down = false),
            child: AnimatedScale(
              scale: down && widget.pointerFeedback && !onGlass
                  ? UiScale.pressed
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
                              ? 4
                              : 2,
                        )
                      : null,
                ),
                child: widget.menu
                    ? MenuLabel(child: widget.child)
                    : widget.child,
              ),
            ),
          ),
        ),
      ),
    );
  }
}
