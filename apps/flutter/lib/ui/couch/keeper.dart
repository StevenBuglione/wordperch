import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

class FocusKeeper extends StatefulWidget {
  const FocusKeeper({required this.child, super.key});
  final Widget child;

  static final _wanted = <FocusNode>{};
  static FocusNode? _placed;

  static void want(FocusNode node) {
    _wanted.add(node);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!_wanted.contains(node) || node.context == null) return;
      final now = FocusManager.instance.primaryFocus;
      if (now != null && now == _placed && now != node && _beside(now, node)) {
        node.requestFocus();
      }
    });
  }

  static void forget(FocusNode node) {
    _wanted.remove(node);
    if (_placed == node) _placed = null;
  }

  static bool _beside(FocusNode a, FocusNode b) =>
      a.enclosingScope == b.enclosingScope ||
      (b.enclosingScope?.ancestors.contains(a.enclosingScope) ?? false);

  @override
  State<FocusKeeper> createState() => _FocusKeeperState();
}

class _FocusKeeperState extends State<FocusKeeper> {
  bool _asked = false;
  Timer? _again;

  @override
  void initState() {
    super.initState();
    FocusManager.instance.addListener(_changed);
    HardwareKeyboard.instance.addHandler(_pressed);
    _changed();
  }

  @override
  void dispose() {
    _again?.cancel();
    FocusManager.instance.removeListener(_changed);
    HardwareKeyboard.instance.removeHandler(_pressed);
    super.dispose();
  }

  bool _pressed(KeyEvent event) {
    if (event is KeyDownEvent) FocusKeeper._placed = null;
    return false;
  }

  void _changed() {
    if (_asked) return;
    _asked = true;
    WidgetsBinding.instance
      ..addPostFrameCallback((_) {
        _asked = false;
        if (mounted) _place();
      })
      ..ensureVisualUpdate();
  }

  bool _open(FocusNode node) {
    final context = node.context;
    if (context == null || !context.mounted) return false;
    final box = context.findRenderObject();
    return node.canRequestFocus &&
        !node.skipTraversal &&
        box is RenderBox &&
        box.attached &&
        box.hasSize &&
        !box.size.isEmpty;
  }

  void _place() {
    final now = FocusManager.instance.primaryFocus;
    if (now is! FocusScopeNode || now.context == null) return;
    final open = now.traversalDescendants.where(_open).toList();
    if (open.isEmpty) {
      _again ??= Timer(const Duration(milliseconds: 250), () {
        _again = null;
        if (mounted) _changed();
      });
      return;
    }
    open.sort((a, b) {
      final (first, second) = (a.rect.topLeft, b.rect.topLeft);
      final down = first.dy.compareTo(second.dy);
      return down != 0 ? down : first.dx.compareTo(second.dx);
    });
    final node =
        open.where(FocusKeeper._wanted.contains).firstOrNull ?? open.first;
    FocusKeeper._placed = node;
    node.requestFocus();
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
