import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

class ArrowReach extends StatefulWidget {
  const ArrowReach(this.child, {this.entered = false, super.key});
  final Widget child;
  final bool entered;

  static final _ways = {
    LogicalKeyboardKey.arrowUp: TraversalDirection.up,
    LogicalKeyboardKey.arrowDown: TraversalDirection.down,
    LogicalKeyboardKey.arrowLeft: TraversalDirection.left,
    LogicalKeyboardKey.arrowRight: TraversalDirection.right,
  };
  static final _open = <_ArrowReachState>{};

  static bool writing(BuildContext? at) =>
      at != null &&
      (at is StatefulElement && at.state is EditableTextState ||
          at.findAncestorStateOfType<EditableTextState>() != null);

  static TraversalDirection? _way(KeyEvent event) {
    final way = _ways[event.logicalKey];
    final keys = HardwareKeyboard.instance;
    return event is KeyUpEvent ||
            keys.isAltPressed ||
            keys.isControlPressed ||
            keys.isMetaPressed ||
            keys.isShiftPressed
        ? null
        : way;
  }

  static bool enter(KeyEvent event) {
    final way = _way(event);
    if (way != TraversalDirection.down && way != TraversalDirection.up) {
      return false;
    }
    return _open.any((one) => one._enter(way!));
  }

  @override
  State<ArrowReach> createState() => _ArrowReachState();
}

class _ArrowReachState extends State<ArrowReach> {
  final _node = FocusNode(
    debugLabel: 'Arrow keys',
    canRequestFocus: false,
    skipTraversal: true,
  );

  @override
  void initState() {
    super.initState();
    if (widget.entered) ArrowReach._open.add(this);
  }

  @override
  void dispose() {
    ArrowReach._open.remove(this);
    _node.dispose();
    super.dispose();
  }

  bool _chosen(FocusNode node) {
    var chosen = false;
    node.context?.visitAncestorElements((above) {
      if (above.widget case Semantics(:final properties)) {
        chosen = properties.selected ?? false;
      }
      return !chosen && above != context;
    });
    return chosen;
  }

  bool _enter(TraversalDirection way) {
    if (!TickerMode.valuesOf(context).enabled) return false;
    final lines = _node.traversalDescendants.where(
      (node) => node.context != null && !ArrowReach.writing(node.context),
    );
    final line = lines.where(_chosen).firstOrNull;
    if (line == null) return false;
    line.requestFocus();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (line.hasPrimaryFocus) line.focusInDirection(way);
    });
    WidgetsBinding.instance.ensureVisualUpdate();
    return true;
  }

  KeyEventResult _press(FocusNode _, KeyEvent event) {
    final way = ArrowReach._way(event);
    final now = FocusManager.instance.primaryFocus;
    final across =
        way == TraversalDirection.left || way == TraversalDirection.right;
    if (way == null ||
        now == null ||
        across && ArrowReach.writing(now.context)) {
      return KeyEventResult.ignored;
    }
    return now.focusInDirection(way)
        ? KeyEventResult.handled
        : KeyEventResult.ignored;
  }

  @override
  Widget build(BuildContext context) => Focus(
    focusNode: _node,
    includeSemantics: false,
    onKeyEvent: _press,
    child: widget.child,
  );
}
