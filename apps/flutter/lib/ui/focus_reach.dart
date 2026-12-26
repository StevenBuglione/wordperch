import 'package:flutter/widgets.dart';

import 'motion.dart';
import 'tokens.dart';

class FocusReach extends StatefulWidget {
  const FocusReach({
    required this.above,
    required this.below,
    required this.child,
    super.key,
  });
  final double above, below;
  final Widget child;

  @override
  State<FocusReach> createState() => _FocusReachState();
}

class _FocusReachState extends State<FocusReach> {
  FocusNode? _seen;

  @override
  void initState() {
    super.initState();
    FocusManager.instance.addListener(_moved);
  }

  @override
  void dispose() {
    FocusManager.instance.removeListener(_moved);
    super.dispose();
  }

  void _moved() {
    final manager = FocusManager.instance;
    final node = manager.primaryFocus;
    if (node == _seen) return;
    _seen = node;
    if (node == null ||
        node is FocusScopeNode ||
        manager.highlightMode != FocusHighlightMode.traditional) {
      return;
    }
    WidgetsBinding.instance.addPostFrameCallback((_) => _reveal(node));
  }

  void _reveal(FocusNode node) {
    final at = node.context;
    if (!mounted || !node.hasPrimaryFocus || at == null || !at.mounted) return;
    if (at.findAncestorStateOfType<_FocusReachState>() != this) return;
    if (at.widget is EditableText ||
        at.findAncestorWidgetOfExactType<EditableText>() != null) {
      return;
    }
    final box = at.findRenderObject();
    if (box is! RenderBox || !box.attached || !box.hasSize) return;
    box.showOnScreen(
      rect: Rect.fromLTRB(
        -_beside,
        -widget.above,
        box.size.width + _beside,
        box.size.height + widget.below,
      ),
      duration: motion(context, UiMotion.focusScroll),
    );
  }

  static const _beside = 20.0;

  @override
  Widget build(BuildContext context) => widget.child;
}
