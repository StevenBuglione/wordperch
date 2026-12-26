import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/couch/standing.dart';
import '../../ui/haptics.dart';
import '../../ui/heard_focus.dart';

class LitWords extends StatefulWidget {
  const LitWords(
    this.name,
    this.run, {
    required this.builder,
    this.over = false,
    this.enabled = true,
    this.first = false,
    this.node,
    this.focused,
    super.key,
  });
  final String name;
  final VoidCallback run;
  final Widget Function(BuildContext context, {required bool lit}) builder;
  final bool over, enabled, first;
  final FocusNode? node;
  final ValueChanged<bool>? focused;

  @override
  State<LitWords> createState() => _LitWordsState();
}

class _LitWordsState extends State<LitWords> {
  bool _focus = false;

  @override
  Widget build(BuildContext context) {
    if (!widget.enabled) return widget.builder(context, lit: false);
    if (televisionOf(context)) {
      return Press(
        widget.name,
        widget.run,
        Builder(
          builder: (context) {
            final up = Standing.of(context);
            return Stack(
              clipBehavior: Clip.none,
              children: [
                widget.builder(context, lit: up),
                if (up && FocusRing.wanted(context)) const FocusRing(18),
              ],
            );
          },
        ),
        look: FocusLook.own,
        first: widget.first,
        focusNode: widget.node,
        focusChanged: widget.focused,
      );
    }
    return Semantics(
      button: true,
      label: widget.name,

      onTap: widget.run,
      child: HeardFocus(
        child: FocusableActionDetector(
          focusNode: widget.node,
          mouseCursor: SystemMouseCursors.click,
          onShowFocusHighlight: (on) => setState(() => _focus = on),
          actions: {
            ActivateIntent: CallbackAction<ActivateIntent>(
              onInvoke: (_) {
                widget.run();
                return null;
              },
            ),
          },
          child: widget.builder(context, lit: widget.over || _focus),
        ),
      ),
    );
  }
}

class LitColumn extends StatefulWidget {
  const LitColumn({
    required this.count,
    required this.row,
    required this.choose,
    required this.child,
    this.enabled = true,
    super.key,
  });
  final int count;
  final double row;
  final ValueChanged<int> choose;
  final bool enabled;
  final Widget Function(int? over) child;

  @override
  State<LitColumn> createState() => _LitColumnState();
}

class _LitColumnState extends State<LitColumn> {
  int? _over;

  void _slide(PointerEvent event) {
    if (!widget.enabled) return;
    final at = (event.localPosition.dy / widget.row).floor();
    final next = at < 0 || at >= widget.count ? null : at;
    if (next == _over) return;
    if (next != null) Haptics.selection();
    setState(() => _over = next);
  }

  void _let(PointerEvent _) {
    final over = _over;
    setState(() => _over = null);
    if (over != null && widget.enabled) widget.choose(over);
  }

  @override
  Widget build(BuildContext context) => televisionOf(context)
      ? widget.child(null)
      : Listener(
          behavior: HitTestBehavior.opaque,
          onPointerDown: _slide,
          onPointerMove: _slide,
          onPointerUp: _let,
          onPointerCancel: (_) => setState(() => _over = null),
          child: widget.child(_over),
        );
}
